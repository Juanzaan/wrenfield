//! Launcher GUI state and painting (Day 4: accounts drawer, profiles, servers, version picker).
//!
//! `App` owns the UI state and GDI painting; Win32 calls are confined to `win32.rs`,
//! `worker.rs` and `accounts.rs`. External effects (opening folders, clipboard, starting the
//! launch or refresh workers, after-launch window action) are queued as [`External`] values
//! and drained by `win32.rs`.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::TryRecvError;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use ojbs_accounts::account_manager::{
    AccountManager, AccountManagerPaths, AccountSummary, RefreshDeadline,
    DEFAULT_REFRESH_MARGIN_SECS,
};
use ojbs_accounts::lunar_alt::{self as lunar_alt_store, AltStore};
use ojbs_accounts::social_store::SocialStore;
use windows::Win32::Foundation::COLORREF;

use super::accounts::{
    self, ExpiryState, RefreshEvent, RefreshHandle, SignInEvent, SignInHandle,
};
use super::config::{
    ConfigPaths, GuiConfig, JvmTuningField, LowLatencyConfig, OptiFineConfig, OptiFineField,
    COLLECTOR_G1, COLLECTOR_ZGC, GAME_HEIGHT_MAX, GAME_HEIGHT_MIN, GAME_RES_STEP, GAME_WIDTH_MAX,
    GAME_WIDTH_MIN, LOG_SEARCH_MAX_CHARS, MEMORY_MAX_MB, MEMORY_MIN_MB, MEMORY_STEP_MB,
    OPTIFINE_AA_LEVEL_MAX, OPTIFINE_CHUNK_UPDATES_MAX, OPTIFINE_CHUNK_UPDATES_MIN,
    OPTIFINE_MIPMAP_LEVELS_MAX,
};
use super::integration::{self, UpdateLevel};
use super::launch_options::{self, ProfileLaunchOptions};
use super::lunar_assets;
use super::profiles::{
    self, LunarImportAction, LunarImportOutcome, LunarImportPreview, ProfileStore, ProfileSummary,
};
use super::render::{Align, FontRole, Rect, Renderer, RgbaFit, RgbaImage};
use super::servers::{self, PingState, ServerEntry, ServerStatus};
use super::theme::{self, Metrics};
use super::versions;
use super::worker::{self, LaunchJob, Stage, Stream, WorkerEvent, WorkerHandle};
use crate::deeplink::{self, DeepLink, ServerAddress};
use crate::packaging::{self, InstallationMarker, InstallLayout, LauncherPaths};
use crate::profile::LunarLauncherSettings;
use crate::updater::{self, UpdateManifest, UpdatePlan};

/// Maximum number of log lines kept in memory for the Logs tab / Copy info tail.
pub const LOG_CAP: usize = 5000;
/// Number of trailing launcher lines captured in the failure card / Copy info block.
pub const TAIL_LINES: usize = 15;
/// Accounts drawer width in DIPs (report §4.3).
pub const DRAWER_W: i32 = 340;
/// One mouse-wheel notch scrolls the Accounts list by this many pixels.
pub const ACCOUNTS_SCROLL_STEP: i32 = 100;
/// Height of one account row slot in the drawer (card plus gap).
const ACCOUNT_ROW_H: i32 = 100;
/// Height of a section eyebrow inside the account list.
const ACCOUNT_SECTION_H: i32 = 26;
/// Recent refresh status lines kept for the Accounts drawer.
pub const REFRESH_LINES_CAP: usize = 4;
/// Recent sign-in status lines kept for the Accounts drawer.
pub const SIGN_IN_LINES_CAP: usize = 6;
/// Memory preset chips on Settings (MB); every value sits inside the stepper range.
pub const MEMORY_PRESETS_MB: [u32; 4] = [2048, 3072, 4096, 6144];
/// Game window preset chips on Settings (width, height).
pub const RESOLUTION_PRESETS: [(u32, u32); 3] = [(1280, 720), (1600, 900), (1920, 1080)];
/// Settings list row height (DIPs).
pub const SETTINGS_ROW_H: i32 = 56;
/// Settings section eyebrow height (DIPs).
pub const SETTINGS_SECTION_H: i32 = 30;
/// One mouse-wheel notch scrolls the Settings list by this many pixels.
pub const SETTINGS_SCROLL_STEP: i32 = 120;
/// FPS-cap stepper grid for the low-latency profile.
pub const FPS_STEP: u32 = 30;
/// First cap chosen when the stepper leaves `0 = automatic`.
pub const FPS_AUTO_START: u32 = 60;
/// GC pause target stepper grid (ms) for the JVM tuning profile.
pub const JVM_PAUSE_STEP: u32 = 5;

/// Sidebar destinations. `Settings` sits at the bottom of the rail; the other three are the
/// main list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Profiles,
    Servers,
    Logs,
    Settings,
}

/// Quick links shown under the Home hero, in Lunar's home order.
pub const HOME_QUICK_LINKS: [Screen; 3] = [Screen::Servers, Screen::Profiles, Screen::Settings];
/// Secondary Home card row height (DIPs); the hero takes the rest.
const HOME_CARDS_H: i32 = 168;
/// Minimum hero height before the Home cards are dropped to keep the launch band.
const HOME_HERO_MIN_H: i32 = 220;
/// Friends pane width beside the Home launch hero (DIPs, research/124 §6.1).
pub const HOME_FRIENDS_W: i32 = 260;
/// Inner width below which the friends pane is dropped and the hero keeps the row.
pub const HOME_FRIENDS_MIN_W: i32 = 960;
/// Most friend rows painted in the Home pane.
pub const HOME_FRIEND_ROWS: usize = 5;
/// Running-instances pill height and corner radius (DIPs); 18 = a full pill at 36.
pub const RUNNING_PILL_H: i32 = 36;
pub const RUNNING_PILL_RADIUS: i32 = 18;
/// Local news feed in the data dir, beside `servers.json`. The launcher only reads it.
pub const HOME_NEWS_FILE: &str = "news.json";
/// Local social store the friends pane reads (the same document the friends UI owns).
pub const HOME_SOCIAL_FILE: &str = "social.json";
/// Caps on one news post before it reaches the Home card.
pub const NEWS_MAX_POSTS: usize = 8;
pub const NEWS_TITLE_MAX: usize = 96;
pub const NEWS_BODY_MAX: usize = 200;
pub const NEWS_TAG_MAX: usize = 20;
/// Tiles the quick-play carousel moves per step when two fit.
pub const CAROUSEL_PAGE: usize = 2;

impl Screen {
    pub const TOP: [Screen; 4] = [Screen::Home, Screen::Profiles, Screen::Servers, Screen::Logs];

    pub fn label(self) -> &'static str {
        match self {
            Screen::Home => "Home",
            Screen::Profiles => "Profiles",
            Screen::Servers => "Servers",
            Screen::Logs => "Logs",
            Screen::Settings => "Settings",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Screen::Home => "Selected version, launch action and status at a glance.",
            Screen::Profiles => "Lunar profiles and per-profile mod summaries.",
            Screen::Servers => "Saved servers for quickplay joins.",
            Screen::Logs => "Live launcher and game log stream.",
            Screen::Settings => "Memory, paths and launcher defaults for this install.",
        }
    }
}

// ---------------------------------------------------------------------------
// Lunar shell: icon rail, caption buttons and the 40 px topbar
// ---------------------------------------------------------------------------

/// One entry of Lunar's launcher icon rail, in Lunar's order (research/124
/// §3.1), plus the two surfaces this build adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailEntry {
    Launchpad,
    Versions,
    Explore,
    Servers,
    Satellite,
    News,
    Store,
    Logs,
    Settings,
}

impl RailEntry {
    pub const ALL: [RailEntry; 9] = [
        RailEntry::Launchpad,
        RailEntry::Versions,
        RailEntry::Explore,
        RailEntry::Servers,
        RailEntry::Satellite,
        RailEntry::News,
        RailEntry::Store,
        RailEntry::Logs,
        RailEntry::Settings,
    ];
    pub const COUNT: usize = Self::ALL.len();

    pub fn label(self) -> &'static str {
        match self {
            RailEntry::Launchpad => "Home",
            RailEntry::Versions => "Profiles",
            RailEntry::Explore => "Explore",
            RailEntry::Servers => "Servers",
            RailEntry::Satellite => "Friends",
            RailEntry::News => "News",
            RailEntry::Store => "Store",
            RailEntry::Logs => "Logs",
            RailEntry::Settings => "Settings",
        }
    }

    /// The page this entry opens. `None` means Lunar has the surface but this
    /// build does not: the chip stays visible, dimmed, with a tooltip.
    pub fn screen(self) -> Option<Screen> {
        match self {
            RailEntry::Launchpad => Some(Screen::Home),
            RailEntry::Versions => Some(Screen::Profiles),
            RailEntry::Servers => Some(Screen::Servers),
            RailEntry::Logs => Some(Screen::Logs),
            RailEntry::Settings => Some(Screen::Settings),
            RailEntry::Explore | RailEntry::Satellite | RailEntry::News | RailEntry::Store => None,
        }
    }

    pub fn available(self) -> bool {
        self.screen().is_some()
    }

    /// Dimmed entries explain themselves on hover.
    pub fn tooltip(self) -> Option<&'static str> {
        match self {
            RailEntry::Explore => Some("Explore isn't available in this build"),
            RailEntry::Satellite => Some("Friends and chat aren't available in this build"),
            RailEntry::News => Some("News isn't available in this build"),
            RailEntry::Store => Some("Store isn't available in this build"),
            _ => None,
        }
    }
}

/// A custom caption button in the topbar (the window is frameless).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowControl {
    Minimize,
    Maximize,
    Close,
}

impl WindowControl {
    pub const ALL: [WindowControl; 3] = [
        WindowControl::Minimize,
        WindowControl::Maximize,
        WindowControl::Close,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WindowControl::Minimize => "Minimize",
            WindowControl::Maximize => "Maximize",
            WindowControl::Close => "Close",
        }
    }
}

/// Rail chip size in DIPs (Lunar's 28x28 icon button) and the 4 px gap.
pub const RAIL_CHIP: i32 = theme::ICON_BTN;
pub const RAIL_CHIP_GAP: i32 = 4;
/// Gap between the brand mark and the first rail chip.
pub const RAIL_BRAND_GAP: i32 = 16;

/// Rect of one rail chip, chip `index`, starting at `origin_x` inside `bar`.
pub fn rail_chip_rect(bar: Rect, m: Metrics, origin_x: i32, index: usize) -> Rect {
    let size = m.px(RAIL_CHIP);
    let step = size + m.px(RAIL_CHIP_GAP);
    Rect::new(
        origin_x + step * index as i32,
        bar.y + (bar.h - size) / 2,
        size,
        size,
    )
}

/// Rail hit mapping: the entry under a client point, if any.
pub fn rail_entry_at(x: i32, y: i32, bar: Rect, m: Metrics, origin_x: i32) -> Option<RailEntry> {
    RailEntry::ALL
        .iter()
        .enumerate()
        .find(|(index, _)| rail_chip_rect(bar, m, origin_x, *index).contains(x, y))
        .map(|(_, entry)| *entry)
}

/// Fixed topbar geometry. Text-dependent widths (brand, account label) are
/// inputs so this stays pure and testable without a DC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopbarLayout {
    pub bar: Rect,
    pub brand: Rect,
    pub rail_origin: i32,
    pub chips: [Rect; RailEntry::COUNT],
    pub account: Rect,
    pub inbox: Rect,
    pub minimize: Rect,
    pub maximize: Rect,
    pub close: Rect,
}

impl TopbarLayout {
    /// Caption buttons left to right.
    pub fn controls(&self) -> [(WindowControl, Rect); 3] {
        [
            (WindowControl::Minimize, self.minimize),
            (WindowControl::Maximize, self.maximize),
            (WindowControl::Close, self.close),
        ]
    }
}

/// Lay the topbar out from the right: caption cells flush to the window edge,
/// then inbox and the account chip; the rail starts after the brand on the left.
pub fn topbar_layout(bar: Rect, m: Metrics, brand_right: i32, account_w: i32) -> TopbarLayout {
    let ctrl_w = m.px(theme::WINDOW_CONTROL_W);
    let close = Rect::new(bar.right() - ctrl_w, bar.y, ctrl_w, bar.h);
    let maximize = Rect::new(close.x - ctrl_w, bar.y, ctrl_w, bar.h);
    let minimize = Rect::new(maximize.x - ctrl_w, bar.y, ctrl_w, bar.h);

    let icon = m.px(theme::ICON_BTN);
    let inbox = Rect::new(
        minimize.x - m.px(8) - icon,
        bar.y + (bar.h - icon) / 2,
        icon,
        icon,
    );

    let chip_h = m.px(32);
    let account = Rect::new(
        inbox.x - m.px(10) - account_w,
        bar.y + (bar.h - chip_h) / 2,
        account_w,
        chip_h,
    );

    let pad_l = m.px(theme::TOPBAR_PAD_L);
    let brand = Rect::new(bar.x + pad_l, bar.y, (brand_right - bar.x - pad_l).max(0), bar.h);
    let rail_origin = brand_right + m.px(RAIL_BRAND_GAP);
    let mut chips = [Rect::default(); RailEntry::COUNT];
    for (index, chip) in chips.iter_mut().enumerate() {
        *chip = rail_chip_rect(bar, m, rail_origin, index);
    }
    TopbarLayout {
        bar,
        brand,
        rail_origin,
        chips,
        account,
        inbox,
        minimize,
        maximize,
        close,
    }
}

/// Text input fields owned by `App` (keyboard focus).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    OfflineName,
    ServerName,
    ServerAddress,
    ServerPort,
    ServerNote,
    ServerSearch,
    ExtraJvmArgs,
    ProfileName,
    ProfileSettingKey,
    ProfileSettingValue,
    // Settings tab.
    SettingsSearch,
    GameDir,
    JavaPath,
    UpdateChannel,
    // Logs tab.
    LogSearch,
    // Profiles tab (per-profile launch override editor).
    ProfileExtraJvmArgs,
    // Profiles tab (Import from Lunar panel).
    LunarImportSource,
}

impl Field {
    /// Tab order within the field's own form.
    pub fn next(self) -> Field {
        match self {
            Field::OfflineName => Field::OfflineName,
            Field::ServerName => Field::ServerAddress,
            Field::ServerAddress => Field::ServerPort,
            Field::ServerPort => Field::ServerNote,
            Field::ServerNote => Field::ServerName,
            Field::ServerSearch => Field::ServerName,
            Field::ExtraJvmArgs => Field::ExtraJvmArgs,
            Field::ProfileName => Field::ProfileName,
            Field::ProfileSettingKey => Field::ProfileSettingValue,
            Field::ProfileSettingValue => Field::ProfileSettingKey,
            Field::SettingsSearch => Field::SettingsSearch,
            Field::GameDir => Field::GameDir,
            Field::JavaPath => Field::JavaPath,
            Field::UpdateChannel => Field::UpdateChannel,
            Field::LogSearch => Field::LogSearch,
            Field::ProfileExtraJvmArgs => Field::ProfileExtraJvmArgs,
            Field::LunarImportSource => Field::LunarImportSource,
        }
    }

    pub fn max_len(self) -> usize {
        match self {
            Field::OfflineName => 16,
            Field::ServerName => servers::MAX_NAME_LEN,
            Field::ServerAddress => servers::MAX_ADDRESS_LEN,
            Field::ServerPort => 5,
            Field::ServerNote => servers::MAX_NOTE_LEN,
            Field::ServerSearch => 64,
            Field::ExtraJvmArgs => super::config::MAX_EXTRA_JVM_ARGS_CHARS,
            Field::ProfileName => profiles::MAX_PROFILE_NAME_CHARS,
            Field::ProfileSettingKey => profiles::MAX_SETTING_KEY_CHARS,
            Field::ProfileSettingValue => 256,
            Field::SettingsSearch => 64,
            Field::GameDir => 260,
            Field::JavaPath => 260,
            Field::UpdateChannel => 32,
            Field::LogSearch => LOG_SEARCH_MAX_CHARS,
            Field::ProfileExtraJvmArgs => super::config::MAX_EXTRA_JVM_ARGS_CHARS,
            Field::LunarImportSource => 260,
        }
    }
}

/// Cursor shape requested by the hovered hit region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorStyle {
    Arrow,
    Hand,
    IBeam,
}

/// Editable fields of the Servers tab form.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerForm {
    pub name: String,
    pub address: String,
    pub port: String,
    pub note: String,
}

impl ServerForm {
    pub fn from_entry(entry: &ServerEntry) -> Self {
        Self {
            name: entry.name.clone(),
            address: entry.address.clone(),
            port: entry.port.map(|p| p.to_string()).unwrap_or_default(),
            note: entry.note.clone().unwrap_or_default(),
        }
    }
}

/// Row context menu: which saved server it targets and where it was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ServerMenu {
    index: usize,
    x: i32,
    y: i32,
}

/// Everything one painted server row needs, copied out of `App` before drawing.
#[derive(Debug, Clone)]
struct ServerRowView {
    index: usize,
    name: String,
    address: String,
    note: String,
    state: PingState,
    status: Option<ServerStatus>,
    last_ping: Option<Instant>,
    favicon_key: String,
}

/// Every clickable region is registered with one of these during paint.
///
/// Not `Copy`: the profile write actions carry owned strings / JSON values. Compare with
/// `==` and clone when the same action is needed twice.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Nav(Screen),
    Play,
    CancelLaunch,
    CopyInfo,
    LogFilter(LogFilter),
    VersionChip,
    DismissVersionMenu,
    SelectVersion(usize),
    VersionPrev,
    VersionNext,
    ProfileChip,
    DismissProfileMenu,
    AccountChip,
    CloseDrawer,
    DrawerDismiss,
    SwitchAccount(usize),
    RefreshAccount(usize),
    RemoveAccount(usize),
    RefreshDueAccounts,
    ImportLunarAccounts,
    AddFromAltManager,
    ExportAccountsJson,
    ImportAccountsJson,
    AddMicrosoftAccount,
    CancelSignIn,
    ReloadAccounts,
    FocusField(Field),
    UseOffline,
    SelectProfile(usize),
    UseProfile(usize),
    OpenProfileFolder(usize),
    ReloadProfiles,
    CreateProfile,
    DuplicateProfile(usize),
    RenameProfile(usize),
    DeleteProfile(usize),
    SetProfileIcon(usize, String, String),
    EditProfileSetting(usize, String, String, serde_json::Value),
    SelectProfileSettingFile(usize),
    PreviewLunarImport,
    ConfirmLunarImport,
    CancelLunarImport,
    SelectServer(usize),
    JoinServer(usize),
    PingServer(usize),
    RefreshServerPings,
    CycleServerSort,
    OpenServerMenu(usize),
    CloseServerMenu,
    ServerMenuJoin(usize),
    ServerMenuEdit(usize),
    ServerMenuRemove(usize),
    ServerMenuRefresh(usize),
    SaveServer,
    NewServer,
    RemoveServer,
    GoSettings,
    MemoryDown,
    MemoryUp,
    ResolutionWidthDown,
    ResolutionWidthUp,
    ResolutionHeightDown,
    ResolutionHeightUp,
    ToggleFullscreen,
    ToggleIsolateVersions,
    ToggleProfileOptions,
    OpenDataFolder,
    OpenLogsFolder,
    OpenLunarFolder,
    ResetFromLunar,
    OpenInstallFolder,
    CheckUpdates,
    ApplyUpdate,
    RegisterProtocol,
    DismissDeepLink,
    // -- settings breadth --
    MemoryPreset(u32),
    MemoryDetect,
    ResolutionPreset(u32, u32),
    LowLatencyToggle(LowLatencyField),
    LowLatencyFpsDown,
    LowLatencyFpsUp,
    LowLatencyPreRenderDown,
    LowLatencyPreRenderUp,
    JvmTuningToggle(JvmTuningField),
    JvmPauseDown,
    JvmPauseUp,
    JvmCollectorCycle,
    // -- OptiFine performance --
    OptiFineToggle(OptiFineField),
    OptifineToggle(OptiFineField),
    OptiFineAaDown,
    OptiFineAaUp,
    OptiFineAaLevelDown,
    OptiFineAaLevelUp,
    OptiFineChunkUpdatesDown,
    OptiFineChunkUpdatesUp,
    OptiFineChunkUpdateDown,
    OptiFineChunkUpdateUp,
    OptiFineMipmapsDown,
    OptiFineMipmapsUp,
    OptiFineMipmapDown,
    OptiFineMipmapUp,
    OptiFineMipmapLevelsDown,
    OptiFineMipmapLevelsUp,
    OptiFineReset,
    ResetOptiFine,
    ResetOptiFineToLunar,
    ResetOptiFineToLunarDefaults,
    ResetOptiFineDefaults,
    ResetOptiFineFromLunar,
    ToggleAfterLaunch,
    ToggleHideToTray,
    ToggleAutoUpdate,
    ToggleMirrorToLunar,
    ToggleJavaAutoDownload,
    CycleAssetsMode,
    OpenJavaStore,
    ClearSettingsSearch,
    // -- logs --
    ToggleLogRegex,
    ClearLogSearch,
    CopyLogs,
    RelaunchLaunch,
    // -- per-profile launch overrides --
    ToggleProfileOptionsEditor,
    ProfileMemoryDown,
    ProfileMemoryUp,
    ProfileWidthDown,
    ProfileWidthUp,
    ProfileHeightDown,
    ProfileHeightUp,
    ToggleProfileFullscreen,
    // -- shell chrome --
    /// Custom caption button (the window is frameless).
    Window(WindowControl),
    /// Notification bell / inbox placeholder.
    ToggleInbox,
    /// A Lunar rail entry this build does not have; dimmed with a tooltip.
    RailUnavailable(RailEntry),
    /// Step the Home quick-play carousel back one page.
    CarouselPrev,
    /// Step the Home quick-play carousel forward one page.
    CarouselNext,
    /// Open one Home quick-play tile in the Servers tab.
    QuickPlayTile(usize),
}

/// Boolean sub-options of the low-latency profile, each one a Settings toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LowLatencyField {
    Enabled,
    Vsync,
    ExclusiveFullscreen,
    TimerResolution,
    GcPreset,
    RawInput,
}

impl LowLatencyField {
    pub const ALL: [LowLatencyField; 6] = [
        LowLatencyField::Enabled,
        LowLatencyField::Vsync,
        LowLatencyField::ExclusiveFullscreen,
        LowLatencyField::TimerResolution,
        LowLatencyField::GcPreset,
        LowLatencyField::RawInput,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LowLatencyField::Enabled => "Low latency mode",
            LowLatencyField::Vsync => "VSync",
            LowLatencyField::ExclusiveFullscreen => "Exclusive fullscreen",
            LowLatencyField::TimerResolution => "High-resolution timer",
            LowLatencyField::GcPreset => "GC preset",
            LowLatencyField::RawInput => "Raw input",
        }
    }

    pub fn get(self, cfg: &LowLatencyConfig) -> bool {
        match self {
            LowLatencyField::Enabled => cfg.enabled,
            LowLatencyField::Vsync => cfg.vsync,
            LowLatencyField::ExclusiveFullscreen => cfg.exclusive_fullscreen,
            LowLatencyField::TimerResolution => cfg.timer_resolution,
            LowLatencyField::GcPreset => cfg.gc_preset,
            LowLatencyField::RawInput => cfg.raw_input,
        }
    }

    pub fn set(self, cfg: &mut LowLatencyConfig, value: bool) {
        match self {
            LowLatencyField::Enabled => cfg.enabled = value,
            LowLatencyField::Vsync => cfg.vsync = value,
            LowLatencyField::ExclusiveFullscreen => cfg.exclusive_fullscreen = value,
            LowLatencyField::TimerResolution => cfg.timer_resolution = value,
            LowLatencyField::GcPreset => cfg.gc_preset = value,
            LowLatencyField::RawInput => cfg.raw_input = value,
        }
    }
}

/// Window behaviour on `Spawned` (report §4.7 `afterLaunch`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterLaunch {
    Hide,
    Minimize,
    Keep,
}

impl AfterLaunch {
    pub fn from_config(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "hide" => AfterLaunch::Hide,
            "minimize" | "minimise" | "minimized" | "minimised" => AfterLaunch::Minimize,
            _ => AfterLaunch::Keep,
        }
    }

    /// Window operation for the after-launch action. `Hide` keeps the process alive in the
    /// tray (the tray icon exists from startup); `Minimize` leaves it on the taskbar.
    pub fn window_command(self) -> AfterLaunchCommand {
        match self {
            AfterLaunch::Hide => AfterLaunchCommand::Hide,
            AfterLaunch::Minimize => AfterLaunchCommand::Minimize,
            AfterLaunch::Keep => AfterLaunchCommand::Keep,
        }
    }
}

/// What `win32.rs` does to the window once the game has spawned. Pure so the hide/minimize
/// mapping is testable without a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterLaunchCommand {
    /// `ShowWindow(SW_HIDE)`; the process stays alive in the tray.
    Hide,
    /// `ShowWindow(SW_MINIMIZE)`; still on the taskbar.
    Minimize,
    /// Leave the window as it is.
    Keep,
}

/// Side effects the Win32 layer performs after an input event or worker event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum External {
    OpenPath(PathBuf),
    /// Start one launch worker; `win32.rs` attaches the returned handle back onto `App`.
    StartLaunch(Box<LaunchJob>),
    /// Start one background token refresh (network); `win32.rs` attaches the handle.
    StartRefresh {
        accounts_path: PathBuf,
        local_id: String,
    },
    /// Start one interactive Microsoft sign-in (network); `win32.rs` attaches the handle.
    StartSignIn {
        accounts_path: PathBuf,
        lunar_dir: PathBuf,
    },
    /// Hide / minimize / keep the launcher window when the game spawns.
    AfterLaunch(AfterLaunch),
    /// Copy text to the clipboard (failure card "Copy info").
    CopyText(String),
    /// Write `HKCU\Software\Classes\ojbs` for `ojbs://` links; the Win32 layer reports back.
    RegisterProtocol(PathBuf),
    /// Run one caption-button command against the frameless window.
    Window(WindowControl),
}

/// Status strip tone (drives the dot colour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Idle,
    Info,
    Ok,
    Warn,
    Error,
}

/// Which stream a log line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    Launcher,
    GameOut,
    GameErr,
}

/// One line in the bounded Logs tab buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub kind: LogKind,
    pub text: String,
}

/// Logs tab filter chips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Launcher,
    Game,
}

impl LogFilter {
    pub fn label(self) -> &'static str {
        match self {
            LogFilter::All => "All",
            LogFilter::Launcher => "Launcher",
            LogFilter::Game => "Game",
        }
    }

    pub fn matches(self, kind: LogKind) -> bool {
        match self {
            LogFilter::All => true,
            LogFilter::Launcher => kind == LogKind::Launcher,
            LogFilter::Game => matches!(kind, LogKind::GameOut | LogKind::GameErr),
        }
    }
}

// ---------------------------------------------------------------------------
// Settings catalogue + search
// ---------------------------------------------------------------------------

/// Widget painted on the right of one Settings row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingControl {
    VersionStepper,
    GameDirInput,
    IsolateToggle,
    AssetsCycle,
    MemoryStepper,
    MemoryPresets,
    ResolutionStepper,
    ResolutionPresets,
    FullscreenToggle,
    ExtraJvmInput,
    LowLatencyToggle(LowLatencyField),
    FpsStepper,
    PreRenderStepper,
    JvmTuningToggle(JvmTuningField),
    JvmPauseStepper,
    JvmCollectorCycle,
    // -- OptiFine --
    OptiFineToggle(OptiFineField),
    OptifineToggle(OptiFineField),
    OptiFineAaStepper,
    OptiFineAaLevelStepper,
    OptiFineChunkUpdatesStepper,
    OptiFineChunkUpdateStepper,
    OptiFineMipmapsStepper,
    OptiFineMipmapStepper,
    OptiFineMipmapLevelsStepper,
    ResetOptiFine,
    JavaPathInput,
    JavaAutoDownloadToggle,
    JavaStore,
    AfterLaunchCycle,
    HideToTrayToggle,
    AutoUpdateToggle,
    UpdateChannelInput,
    MirrorToggle,
    UpdateButtons,
    InstallInfo,
    RegisterProtocol,
    FolderButtons,
    ResetLunar,
    AboutInfo,
}

/// One searchable Settings row: name + description + hidden keywords + its control.
#[derive(Debug, Clone, Copy)]
pub struct SettingSpec {
    pub section: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub keywords: &'static [&'static str],
    pub control: SettingControl,
}

const SETTINGS_ROWS: &[SettingSpec] = &[
    // -- GAME --
    SettingSpec { section: "GAME", name: "Minecraft version", description: "Installed version used for the next launch.", keywords: &["version", "minecraft", "game"], control: SettingControl::VersionStepper },
    SettingSpec { section: "GAME", name: "Game directory", description: "Folder for versions, assets, saves and mods.", keywords: &["path", "minecraft", "directory", "game"], control: SettingControl::GameDirInput },
    SettingSpec { section: "GAME", name: "Isolate versions", description: "Run each version from gameDir\\versions\\<version>.", keywords: &["isolation", "instance", "version"], control: SettingControl::IsolateToggle },
    SettingSpec { section: "GAME", name: "Assets mode", description: "default, Lunar shared assets or custom:<dir>.", keywords: &["assets", "resources", "lunar"], control: SettingControl::AssetsCycle },
    // -- MEMORY & WINDOW --
    SettingSpec { section: "MEMORY & WINDOW", name: "Allocated memory", description: "Java heap for the game (-Xmx), stepped in 512 MB.", keywords: &["ram", "heap", "memory", "xmx"], control: SettingControl::MemoryStepper },
    SettingSpec { section: "MEMORY & WINDOW", name: "Memory presets", description: "Quick heap values, or detect half of physical RAM.", keywords: &["ram", "heap", "memory", "preset", "detect"], control: SettingControl::MemoryPresets },
    SettingSpec { section: "MEMORY & WINDOW", name: "Game resolution", description: "Window width and height sent as --width/--height.", keywords: &["window", "resolution", "width", "height", "size"], control: SettingControl::ResolutionStepper },
    SettingSpec { section: "MEMORY & WINDOW", name: "Resolution presets", description: "720p, 900p or 1080p window sizes.", keywords: &["window", "resolution", "preset", "size"], control: SettingControl::ResolutionPresets },
    SettingSpec { section: "MEMORY & WINDOW", name: "Fullscreen", description: "Launch the game fullscreen instead of windowed.", keywords: &["window", "fullscreen", "display"], control: SettingControl::FullscreenToggle },
    SettingSpec { section: "MEMORY & WINDOW", name: "Extra JVM args", description: "Space-split, quotes group, 512 character cap.", keywords: &["jvm", "java", "args", "flags"], control: SettingControl::ExtraJvmInput },
    // -- PERFORMANCE --
    SettingSpec { section: "PERFORMANCE", name: "Low latency mode", description: "JVM tuning preset for frame pacing and input.", keywords: &["performance", "latency", "fps"], control: SettingControl::LowLatencyToggle(LowLatencyField::Enabled) },
    SettingSpec { section: "PERFORMANCE", name: "VSync", description: "Low-latency sub-option: synchronise with the display.", keywords: &["performance", "latency", "vsync"], control: SettingControl::LowLatencyToggle(LowLatencyField::Vsync) },
    SettingSpec { section: "PERFORMANCE", name: "FPS cap", description: "0 = automatic (refresh rate minus headroom).", keywords: &["performance", "latency", "fps", "cap"], control: SettingControl::FpsStepper },
    SettingSpec { section: "PERFORMANCE", name: "Pre-rendered frames", description: "Frames queued ahead of the display (1-8).", keywords: &["performance", "latency", "prerender", "frames"], control: SettingControl::PreRenderStepper },
    SettingSpec { section: "PERFORMANCE", name: "Exclusive fullscreen", description: "Low-latency sub-option: take the display exclusively.", keywords: &["performance", "latency", "fullscreen"], control: SettingControl::LowLatencyToggle(LowLatencyField::ExclusiveFullscreen) },
    SettingSpec { section: "PERFORMANCE", name: "High-resolution timer", description: "Low-latency sub-option: raise the Windows timer rate.", keywords: &["performance", "latency", "timer"], control: SettingControl::LowLatencyToggle(LowLatencyField::TimerResolution) },
    SettingSpec { section: "PERFORMANCE", name: "GC preset", description: "Low-latency sub-option: tuned garbage collector flags.", keywords: &["performance", "latency", "gc", "jvm"], control: SettingControl::LowLatencyToggle(LowLatencyField::GcPreset) },
    SettingSpec { section: "PERFORMANCE", name: "Raw input", description: "Low-latency sub-option: bypass mouse acceleration.", keywords: &["performance", "latency", "mouse", "input"], control: SettingControl::LowLatencyToggle(LowLatencyField::RawInput) },
    SettingSpec { section: "PERFORMANCE", name: "GC pause target", description: "MaxGCPauseMillis for the G1 preset (5-200 ms, default 20).", keywords: &["performance", "gc", "pause", "jvm"], control: SettingControl::JvmPauseStepper },
    SettingSpec { section: "PERFORMANCE", name: "GC collector", description: "G1 or ZGC; ZGC needs Java 11+ and falls back on Java 8.", keywords: &["performance", "gc", "collector", "zgc", "g1"], control: SettingControl::JvmCollectorCycle },
    SettingSpec { section: "PERFORMANCE", name: "Secure mode", description: "Disable the JVM attach mechanism unless overridden.", keywords: &["performance", "gc", "secure", "attach", "jvm"], control: SettingControl::JvmTuningToggle(JvmTuningField::Secure) },
    SettingSpec { section: "PERFORMANCE", name: "Parallel reference processing", description: "JVM tuning: add -XX:+ParallelRefProcEnabled.", keywords: &["performance", "gc", "reference", "jvm"], control: SettingControl::JvmTuningToggle(JvmTuningField::ParallelRefProc) },
    SettingSpec { section: "PERFORMANCE", name: "Disable explicit GC", description: "JVM tuning: ignore System.gc() with -XX:+DisableExplicitGC.", keywords: &["performance", "gc", "explicit", "jvm"], control: SettingControl::JvmTuningToggle(JvmTuningField::DisableExplicitGc) },
    SettingSpec { section: "PERFORMANCE", name: "Pre-touch heap", description: "JVM tuning: -Xms equals -Xmx plus -XX:+AlwaysPreTouch.", keywords: &["performance", "gc", "heap", "pretouch", "jvm"], control: SettingControl::JvmTuningToggle(JvmTuningField::PreTouch) },
    SettingSpec { section: "PERFORMANCE", name: "Cap concurrent GC threads", description: "JVM tuning: -XX:ConcGCThreads at most 2.", keywords: &["performance", "gc", "threads", "jvm"], control: SettingControl::JvmTuningToggle(JvmTuningField::ConcThreads) },
    SettingSpec { section: "PERFORMANCE", name: "Thread priority policy", description: "Experiment: -XX:ThreadPriorityPolicy=1.", keywords: &["performance", "gc", "priority", "threads", "jvm"], control: SettingControl::JvmTuningToggle(JvmTuningField::ThreadPriority) },
    SettingSpec { section: "PERFORMANCE", name: "Disable JVM attach", description: "JVM tuning: -XX:+DisableAttachMechanism (secure mode by default).", keywords: &["performance", "gc", "attach", "jvm"], control: SettingControl::JvmTuningToggle(JvmTuningField::Attach) },
    SettingSpec { section: "PERFORMANCE", name: "GC log", description: "Write logs/gc.log with rotated GC logging.", keywords: &["performance", "gc", "log", "jvm"], control: SettingControl::JvmTuningToggle(JvmTuningField::GcLog) },
    // -- OPTIFINE --
    SettingSpec { section: "OPTIFINE", name: "Fast Render", description: "OptiFine chunk render path.", keywords: &["optifine", "performance", "fast", "render"], control: SettingControl::OptiFineToggle(OptiFineField::FastRender) },
    SettingSpec { section: "OPTIFINE", name: "Render Regions", description: "OptiFine region-based chunk visibility.", keywords: &["optifine", "performance", "regions"], control: SettingControl::OptiFineToggle(OptiFineField::RenderRegions) },
    SettingSpec { section: "OPTIFINE", name: "AA level", description: "Antialiasing level (0 = off).", keywords: &["optifine", "aa", "antialiasing"], control: SettingControl::OptiFineAaStepper },
    SettingSpec { section: "OPTIFINE", name: "Smooth FPS", description: "OptiFine smooth FPS limiter.", keywords: &["optifine", "smooth", "fps"], control: SettingControl::OptiFineToggle(OptiFineField::SmoothFps) },
    SettingSpec { section: "OPTIFINE", name: "Chunk updates", description: "Chunk update passes per frame.", keywords: &["optifine", "chunk", "updates"], control: SettingControl::OptiFineChunkUpdatesStepper },
    SettingSpec { section: "OPTIFINE", name: "Mipmaps", description: "Mipmap levels for textures.", keywords: &["optifine", "mipmap", "textures"], control: SettingControl::OptiFineMipmapsStepper },
    SettingSpec { section: "OPTIFINE", name: "VBOs", description: "Use vertex buffer objects.", keywords: &["optifine", "vbo", "vertex"], control: SettingControl::OptiFineToggle(OptiFineField::UseVbo) },
    SettingSpec { section: "OPTIFINE", name: "VBOs", description: "Use vertex buffer objects.", keywords: &["optifine", "vbo", "vertex"], control: SettingControl::OptiFineToggle(OptiFineField::Vbo) },
    SettingSpec { section: "OPTIFINE", name: "Reset OptiFine to Lunar defaults", description: "Restore OptiFine performance values to Lunar defaults.", keywords: &["reset", "optifine", "defaults", "lunar"], control: SettingControl::ResetOptiFine },
    // -- JAVA --
    SettingSpec { section: "JAVA", name: "Java executable", description: "Explicit java.exe; empty auto-detects a Java 8 runtime.", keywords: &["java", "jre", "jdk", "path"], control: SettingControl::JavaPathInput },
    SettingSpec { section: "JAVA", name: "Download Java automatically", description: "Install the Mojang jre-legacy runtime when missing.", keywords: &["java", "jre", "download", "runtime"], control: SettingControl::JavaAutoDownloadToggle },
    SettingSpec { section: "JAVA", name: "Java runtime store", description: "Mojang runtime folder under the game directory.", keywords: &["java", "jre", "store", "runtime", "folder"], control: SettingControl::JavaStore },
    // -- LAUNCHER --
    SettingSpec { section: "LAUNCHER", name: "After launch", description: "Hide, minimize or keep the launcher when the game starts.", keywords: &["window", "after", "launch", "tray"], control: SettingControl::AfterLaunchCycle },
    SettingSpec { section: "LAUNCHER", name: "Hide to tray", description: "The close button hides to the tray instead of exiting.", keywords: &["tray", "close", "window"], control: SettingControl::HideToTrayToggle },
    SettingSpec { section: "LAUNCHER", name: "Auto update", description: "Allow the launcher to apply updates when available.", keywords: &["update", "auto"], control: SettingControl::AutoUpdateToggle },
    SettingSpec { section: "LAUNCHER", name: "Mirror to Lunar", description: "Also write supported settings into Lunar's files.", keywords: &["lunar", "mirror", "sync"], control: SettingControl::MirrorToggle },
    // -- UPDATES --
    SettingSpec { section: "UPDATES", name: "Update channel", description: "Channel name used for update feeds (stable, beta, ...).", keywords: &["update", "channel", "feed"], control: SettingControl::UpdateChannelInput },
    SettingSpec { section: "UPDATES", name: "Update actions", description: "Check the configured manifest, then apply a staged release.", keywords: &["update", "check", "apply", "install"], control: SettingControl::UpdateButtons },
    SettingSpec { section: "UPDATES", name: "Installed marker", description: "Version recorded in installation.json under the install root.", keywords: &["update", "marker", "version", "install"], control: SettingControl::InstallInfo },
    // -- LINKS & FOLDERS --
    SettingSpec { section: "LINKS & FOLDERS", name: "ojbs:// protocol", description: "Register deep links for this user (HKCU only).", keywords: &["deeplink", "protocol", "links", "register"], control: SettingControl::RegisterProtocol },
    SettingSpec { section: "LINKS & FOLDERS", name: "Folders", description: "Open the data, logs or Lunar folder.", keywords: &["folder", "open", "logs", "data", "lunar", "explorer"], control: SettingControl::FolderButtons },
    SettingSpec { section: "LINKS & FOLDERS", name: "Reset from Lunar defaults", description: "Restore memory and game directory from Lunar's launcher.json.", keywords: &["reset", "defaults", "lunar", "memory", "directory"], control: SettingControl::ResetLunar },
    // -- ABOUT --
    SettingSpec { section: "ABOUT", name: "About", description: "Launcher build, install and config path.", keywords: &["about", "version", "config", "path"], control: SettingControl::AboutInfo },
];

/// True when every whitespace-separated token of `query` appears (case-insensitively) in the
/// row's name, description or keywords. An empty query matches every row.
pub fn settings_match(query: &str, spec: &SettingSpec) -> bool {
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return true;
    }
    let mut haystack = format!("{} {}", spec.name, spec.description).to_ascii_lowercase();
    for keyword in spec.keywords {
        haystack.push(' ');
        haystack.push_str(&keyword.to_ascii_lowercase());
    }
    query.split_whitespace().all(|token| haystack.contains(token))
}

/// Total painted height of the filtered Settings rows (section headers included).
fn settings_content_height(rows: &[&SettingSpec], row_h: i32, section_h: i32) -> i32 {
    let mut height = 0;
    let mut last = "";
    for spec in rows {
        if spec.section != last {
            height += section_h;
            last = spec.section;
        }
        height += row_h;
    }
    height
}

// ---------------------------------------------------------------------------
// Minimal regex for the Logs search
// ---------------------------------------------------------------------------

/// One token of the minimal regex: a literal character or `.` (any character).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RxToken {
    Literal(char),
    Any,
}

/// The small regex dialect the Logs search accepts when regex mode is on:
/// literals, `.`, `*` (zero or more of the previous token), `^` / `$` anchors and backslash
/// escapes. Character classes, groups and alternation are not supported; their punctuation
/// matches literally, so an unsupported pattern simply finds nothing rather than erroring.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogPattern {
    tokens: Vec<(RxToken, bool)>,
    anchored_start: bool,
    anchored_end: bool,
}

impl LogPattern {
    pub fn parse(pattern: &str) -> Self {
        let chars: Vec<char> = pattern.chars().collect();
        let mut tokens: Vec<(RxToken, bool)> = Vec::new();
        let mut anchored_start = false;
        let mut anchored_end = false;
        let mut i = 0;
        if chars.first() == Some(&'^') {
            anchored_start = true;
            i = 1;
        }
        while i < chars.len() {
            let c = chars[i];
            if c == '$' && i + 1 == chars.len() {
                anchored_end = true;
            } else if c == '\\' && i + 1 < chars.len() {
                i += 1;
                tokens.push((RxToken::Literal(chars[i]), false));
            } else if c == '.' {
                tokens.push((RxToken::Any, false));
            } else if c == '*' {
                match tokens.last_mut() {
                    Some(last) => last.1 = true,
                    None => tokens.push((RxToken::Literal('*'), false)),
                }
            } else {
                tokens.push((RxToken::Literal(c), false));
            }
            i += 1;
        }
        Self {
            tokens,
            anchored_start,
            anchored_end,
        }
    }

    pub fn matches(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        let starts = if self.anchored_start { 0..=0 } else { 0..=chars.len() };
        for start in starts {
            let mut steps = RX_STEP_LIMIT;
            if self.match_from(0, &chars, start, &mut steps) {
                return true;
            }
        }
        false
    }

    fn match_from(&self, ti: usize, chars: &[char], ci: usize, steps: &mut usize) -> bool {
        if *steps == 0 {
            return false;
        }
        *steps -= 1;
        if ti == self.tokens.len() {
            return !self.anchored_end || ci == chars.len();
        }
        let (token, star) = self.tokens[ti];
        if star {
            let mut end = ci;
            loop {
                if self.match_from(ti + 1, chars, end, steps) {
                    return true;
                }
                if end < chars.len() && rx_token_matches(token, chars[end]) {
                    end += 1;
                } else {
                    return false;
                }
            }
        } else if ci < chars.len() && rx_token_matches(token, chars[ci]) {
            self.match_from(ti + 1, chars, ci + 1, steps)
        } else {
            false
        }
    }
}

/// Backtracking budget: a pathological pattern gives up instead of hanging the UI.
const RX_STEP_LIMIT: usize = 100_000;

fn rx_token_matches(token: RxToken, c: char) -> bool {
    match token {
        RxToken::Literal(want) => want == c,
        RxToken::Any => true,
    }
}

/// Case-insensitive substring test without allocating a lowercase copy per line.
fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let hay: Vec<char> = haystack.chars().flat_map(char::to_lowercase).collect();
    let needle: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    hay.windows(needle.len()).any(|window| window == needle.as_slice())
}

/// Launch state machine (report §4.9).
#[derive(Debug, Clone, PartialEq)]
pub enum LaunchState {
    Idle,
    Preparing {
        stage: Stage,
        /// Determinate asset progress `(done, total)`; `None` = pulsing bar.
        progress: Option<(u64, u64)>,
        started: Instant,
    },
    Launching {
        started: Instant,
    },
    Running {
        pid: u32,
        java: String,
        started: Instant,
    },
    Exiting {
        pid: u32,
        started: Instant,
    },
    Exited {
        code: Option<i32>,
        secs: f32,
        cancelled: bool,
    },
    Failed {
        stage: Stage,
        message: String,
        tail: Vec<String>,
    },
}

#[derive(Debug, Clone)]
struct Hit {
    rect: Rect,
    action: Action,
}

/// Pixel layout derived from the client size and DPI for one paint pass.
#[derive(Debug, Clone, Copy)]
struct Layout {
    w: i32,
    h: i32,
    m: Metrics,
    top_bar: Rect,
    content: Rect,
    inner: Rect,
}

/// Vertical split of the Home page below an optional deep-link banner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HomeBands {
    hero: Rect,
    /// Secondary card row; `None` when the window is too short for both bands.
    cards: Option<Rect>,
    footer: Rect,
}

/// Lay out Home's hero, card row and status footer without painting.
///
/// The hero always wins the space contest: when the card row would leave it under
/// [`HOME_HERO_MIN_H`], cards are dropped rather than squeezing the launch action.
fn home_bands(inner: Rect, top: i32, m: Metrics) -> Option<HomeBands> {
    if inner.w < m.px(320) || inner.h < m.px(220) {
        return None;
    }
    let gap = m.px(theme::CARD_GAP);
    let avail_h = (inner.bottom() - top).max(0);
    if avail_h < m.px(160) {
        return None;
    }
    let footer_h = m.px(92).min((avail_h / 3).max(m.px(64)));
    let footer = Rect::new(inner.x, inner.bottom() - footer_h, inner.w, footer_h);
    let body_h = (footer.y - gap - top).max(0);
    let mut cards_h = m.px(HOME_CARDS_H).min(body_h / 3);
    let mut hero_h = body_h - cards_h - gap;
    if hero_h < m.px(HOME_HERO_MIN_H) {
        cards_h = 0;
        hero_h = body_h;
    }
    if hero_h < m.px(120) {
        return None;
    }
    let hero = Rect::new(inner.x, top, inner.w, hero_h);
    let cards = (cards_h > 0).then(|| Rect::new(inner.x, hero.bottom() + gap, inner.w, cards_h));
    Some(HomeBands {
        hero,
        cards,
        footer,
    })
}

/// Existing navigation action behind one Home quick link.
fn home_quick_link_action(screen: Screen) -> Action {
    match screen {
        Screen::Settings => Action::GoSettings,
        other => Action::Nav(other),
    }
}

// ---------------------------------------------------------------------------
// Home extras: friends pane, running pill, news feed, quick-play carousel
// ---------------------------------------------------------------------------

/// One friend row on Home, copied out of the social store so painting never
/// borrows the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendRow {
    pub name: String,
    pub status: String,
    pub online: bool,
    /// True for the "no friends yet" rows that stand in for an empty store.
    pub placeholder: bool,
}

/// One post of the local news feed (`<data_dir>\news.json`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsPost {
    pub title: String,
    pub body: String,
    pub tag: String,
}

/// Split the Home hero row into the launch card and the friends pane.
///
/// The pane only exists when the row is wide enough for the launch action strip
/// (Play + version + profile chips); otherwise the hero keeps the whole row,
/// exactly as before the pane existed.
fn home_hero_split(hero: Rect, m: Metrics) -> (Rect, Option<Rect>) {
    if hero.w < m.px(HOME_FRIENDS_MIN_W) || hero.h < m.px(240) {
        return (hero, None);
    }
    let gap = m.px(theme::CARD_GAP);
    let friends_w = m.px(HOME_FRIENDS_W).min((hero.w / 3).max(0));
    let launch = Rect::new(hero.x, hero.y, (hero.w - friends_w - gap).max(0), hero.h);
    let friends = Rect::new(hero.right() - friends_w, hero.y, friends_w, hero.h);
    (launch, Some(friends))
}

/// Centred running-instances pill inside a top band, sized to its label.
fn running_pill_rect(band: Rect, m: Metrics, label_w: i32) -> Rect {
    let w = (m.px(36) + label_w + m.px(20)).min(band.w);
    Rect::new(band.x + (band.w - w) / 2, band.y, w, m.px(RUNNING_PILL_H))
}

/// One-line running-instances pill text. `count` is the number of live game
/// processes behind the launch worker; `stopping` is the Exiting phase.
pub fn running_pill_label(
    count: usize,
    version: &str,
    elapsed_secs: u64,
    pid: u32,
    stopping: bool,
) -> String {
    let noun = if count == 1 { "instance" } else { "instances" };
    format!(
        "{count} {noun} {} · Minecraft {version} · {} · pid {pid}",
        if stopping { "stopping" } else { "running" },
        format_mmss(elapsed_secs)
    )
}

/// First visible tile after one carousel step, wrapping by whole pages.
///
/// `visible` is how many tiles the last paint could show; a page is always
/// `visible` tiles so prev/next never leave a half-empty page behind.
fn carousel_step(first: usize, len: usize, visible: usize, delta: isize) -> usize {
    if len == 0 {
        return 0;
    }
    let visible = visible.max(1).min(len);
    let pages = (len + visible - 1) / visible;
    let page = (first / visible) as isize + delta;
    let page = page.rem_euclid(pages.max(1) as isize) as usize;
    (page * visible).min(len - 1)
}

/// Trim and cap a string at `max` characters, marking a cut with an ellipsis.
fn clip_chars(text: &str, max: usize) -> String {
    let text = text.trim();
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}

/// Tolerant parse of a news document: a top-level array of posts, or
/// `{ "posts": [...] }` / `{ "news": [...] }`. Posts without a title are
/// skipped; every text field is capped before it reaches Home.
pub fn parse_news_posts(root: &serde_json::Value) -> Result<Vec<NewsPost>, String> {
    let items = match root {
        serde_json::Value::Array(items) => items,
        serde_json::Value::Object(map) => match map.get("posts").or_else(|| map.get("news")) {
            Some(serde_json::Value::Array(items)) => items,
            _ => return Err("expected a JSON array of posts".to_string()),
        },
        _ => return Err("expected a JSON array of posts".to_string()),
    };
    let mut posts = Vec::new();
    for item in items {
        let Some(obj) = item.as_object() else { continue };
        let text = |keys: &[&str]| -> &str {
            keys.iter()
                .find_map(|key| obj.get(*key).and_then(serde_json::Value::as_str))
                .map(str::trim)
                .unwrap_or("")
        };
        let title = text(&["title", "headline", "name"]);
        if title.is_empty() {
            continue;
        }
        posts.push(NewsPost {
            title: clip_chars(title, NEWS_TITLE_MAX),
            body: clip_chars(
                text(&["body", "summary", "description", "text"]),
                NEWS_BODY_MAX,
            ),
            tag: clip_chars(text(&["tag", "badge", "category"]), NEWS_TAG_MAX),
        });
        if posts.len() == NEWS_MAX_POSTS {
            break;
        }
    }
    Ok(posts)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
}

pub struct App {
    pub config: GuiConfig,
    pub paths: ConfigPaths,
    pub screen: Screen,
    pub hover: Option<Action>,
    pub pressed: Option<Action>,
    pub status_title: &'static str,
    pub status: String,
    pub status_tone: Tone,
    pub launch: LaunchState,
    pub logs: VecDeque<LogEntry>,
    pub log_filter: LogFilter,
    pub last_line: Option<String>,
    pub cancel_requested: bool,
    pub worker: Option<WorkerHandle>,
    // -- Accounts drawer --
    pub drawer_open: bool,
    /// Merged rows from the AccountManager: one per identity, never token material.
    pub accounts: Vec<AccountSummary>,
    /// Typed backend over the ojbs store, Lunar's store and the metadata sidecar.
    pub account_manager: Option<AccountManager>,
    /// Next moment a refresh attempt is warranted (shown in the drawer).
    pub accounts_deadline: Option<RefreshDeadline>,
    pub accounts_error: Option<String>,
    pub accounts_notice: Option<(Tone, String)>,
    pub accounts_restart_note: Option<String>,
    pub offline_input: String,
    pub refresh_lines: VecDeque<String>,
    pub refresh: Option<RefreshHandle>,
    pub refreshing: Option<String>,
    /// `(local_id, display name)` queued by Refresh due; one worker runs at a time.
    pub refresh_queue: VecDeque<(String, String)>,
    pub sign_in_rows: VecDeque<String>,
    pub sign_in: Option<SignInHandle>,
    /// First visible pixel of the drawer list (clamped against `accounts_scroll_max`).
    pub accounts_scroll: i32,
    accounts_scroll_max: i32,
    // -- Profiles tab --
    pub profiles: Vec<ProfileSummary>,
    pub profiles_error: Option<String>,
    pub profiles_notice: Option<(Tone, String)>,
    pub selected_profile: Option<usize>,
    /// Writable view of `profile_manager.json`; `None` when it cannot be parsed safely.
    pub profile_store: Option<ProfileStore>,
    /// Profile index currently being renamed inline (see `Field::ProfileName`).
    pub renaming_profile: Option<usize>,
    pub profile_name_input: String,
    /// Which of [`profiles::PROFILE_SETTING_FILES`] the inline setting editor targets.
    pub profile_setting_file: usize,
    pub profile_setting_key: String,
    pub profile_setting_value: String,
    /// Per-profile override editor expanded (inside the summary box).
    pub profile_options_editor: bool,
    /// Buffer for the profile override's extra JVM args field.
    pub profile_extra_args_input: String,
    /// Lunar root the Import from Lunar panel reads from (user-editable in the panel).
    pub lunar_import_source: String,
    /// Open import preview; `None` closes the panel. Rows come from
    /// [`ProfileStore::preview_lunar_import`].
    pub lunar_import_preview: Option<LunarImportPreview>,
    /// Last completed import (counts shown in the status line).
    pub lunar_import_outcome: Option<LunarImportOutcome>,
    /// Source root captured by the preview, so Confirm imports exactly what was shown.
    lunar_import_source_used: Option<PathBuf>,
    // -- Servers tab --
    pub servers: Vec<ServerEntry>,
    pub servers_error: Option<String>,
    pub servers_notice: Option<(Tone, String)>,
    pub selected_server: Option<usize>,
    pub server_form: ServerForm,
    /// Search text over the saved rows (transient, like the Settings search).
    pub server_search: String,
    /// Current list order (Saved / Name / Players / Latency).
    pub server_sort: servers::ServerSort,
    /// First visible row of the filtered list.
    server_scroll: usize,
    server_scroll_max: usize,
    /// Row rectangles from the last paint (anchors the keyboard context menu).
    server_row_rects: Vec<(usize, Rect)>,
    /// Decoded favicons by `address:port`, filled lazily while painting.
    favicon_cache: HashMap<String, Option<RgbaImage>>,
    /// Row context menu (right click / Apps key).
    server_menu: Option<ServerMenu>,
    /// MOTD/players/latency per saved entry, keyed by address and effective port.
    pub ping_cache: servers::PingCache,
    /// In-flight ping threads; drained on the pulse timer.
    ping_handles: Vec<worker::PingHandle>,
    /// Injected in tests so no test touches the network.
    ping_fn: fn(&str, u16, Duration) -> Result<ServerStatus, String>,
    /// Quickplay target from a dispatched `ojbs://play` link (Home play uses it).
    pub quickplay: Option<ServerAddress>,
    /// One-line deep-link banner on Home (tone, text); `None` hides it.
    pub deeplink_notice: Option<(Tone, String)>,
    // -- Home extras: social, news, quick-play carousel --
    /// Friend rows read from the local social store (empty = placeholder rows).
    pub home_friends: Vec<FriendRow>,
    /// True when the social store loaded (a missing file is a fresh store).
    pub social_reachable: bool,
    pub social_error: Option<String>,
    /// Latest news posts from `<data_dir>\news.json`; empty = labelled static text.
    pub home_news: Vec<NewsPost>,
    pub home_news_error: Option<String>,
    /// First quick-play tile shown by the Home carousel.
    pub home_carousel: usize,
    /// Tiles the carousel could show at the last paint (the prev/next step size).
    carousel_visible: usize,
    // -- Updates / install --
    /// Version stored in the installation marker (refreshed on startup and after an apply).
    pub marker_version: Option<String>,
    /// Last planned update (kept so [Apply update] can run without re-checking).
    pub update_plan: Option<UpdatePlan>,
    /// Target version of [`App::update_plan`].
    update_target_version: String,
    // -- Version picker --
    /// `.minecraft` root scanned for installed versions (defaults to `%APPDATA%\.minecraft`).
    pub mc_root: PathBuf,
    pub installed_versions: Vec<String>,
    pub versions: Vec<String>,
    pub version_menu_open: bool,
    /// Home profile selector, opened by the chip beside the version chip.
    profile_menu_open: bool,
    profile_chip_rect: Option<Rect>,
    // -- Settings search / scroll --
    /// Search text over the Settings rows (transient; values persist, the query does not).
    pub settings_search: String,
    settings_scroll: i32,
    settings_scroll_max: i32,
    // -- Keyboard focus --
    pub focus: Option<Field>,
    pulse: u32,
    lunar_defaults: LunarLauncherSettings,
    lunar_found: bool,
    version_chip_rect: Option<Rect>,
    /// Notification/inbox popover open (placeholder surface).
    inbox_open: bool,
    /// Topbar rects from the last paint (inbox popover/tooltip anchors).
    topbar: Option<TopbarLayout>,
    /// Last `IsZoomed`, pushed from the Win32 layer on resize.
    pub maximized: bool,
    hits: Vec<Hit>,
    layout: Option<Layout>,
    pending: Vec<External>,
}

impl App {
    pub fn new(config: GuiConfig, paths: ConfigPaths) -> Self {
        // Decode the local Lunar UI assets once at startup; a missing folder
        // leaves the cache empty and every screen keeps its vector fallback.
        lunar_assets::ui();
        let lunar_defaults = crate::profile::load(&paths.lunar_settings);
        let lunar_found = paths.lunar_settings.is_file();
        let offline_input = config.account.offline_name.clone();
        let mc_root = worker::default_mc_root();
        let lunar_import_source = paths.lunar_dir.display().to_string();
        let mut app = Self {
            config,
            paths,
            screen: Screen::Home,
            hover: None,
            pressed: None,
            status_title: "Idle",
            status: "Ready. Press Play to launch Minecraft 1.8.9.".to_string(),
            status_tone: Tone::Idle,
            launch: LaunchState::Idle,
            logs: VecDeque::new(),
            log_filter: LogFilter::All,
            last_line: None,
            cancel_requested: false,
            worker: None,
            drawer_open: false,
            accounts: Vec::new(),
            account_manager: None,
            accounts_deadline: None,
            accounts_error: None,
            accounts_notice: None,
            accounts_restart_note: None,
            offline_input,
            refresh_lines: VecDeque::new(),
            refresh: None,
            refreshing: None,
            refresh_queue: VecDeque::new(),
            sign_in_rows: VecDeque::new(),
            sign_in: None,
            accounts_scroll: 0,
            accounts_scroll_max: 0,
            profiles: Vec::new(),
            profiles_error: None,
            profiles_notice: None,
            selected_profile: None,
            profile_store: None,
            renaming_profile: None,
            profile_name_input: String::new(),
            profile_setting_file: 0,
            profile_setting_key: String::new(),
            profile_setting_value: String::new(),
            profile_options_editor: false,
            profile_extra_args_input: String::new(),
            lunar_import_source,
            lunar_import_preview: None,
            lunar_import_outcome: None,
            lunar_import_source_used: None,
            servers: Vec::new(),
            servers_error: None,
            servers_notice: None,
            selected_server: None,
            server_form: ServerForm::default(),
            server_search: String::new(),
            server_sort: servers::ServerSort::default(),
            server_scroll: 0,
            server_scroll_max: 0,
            server_row_rects: Vec::new(),
            favicon_cache: HashMap::new(),
            server_menu: None,
            ping_cache: servers::PingCache::default(),
            ping_handles: Vec::new(),
            ping_fn: servers::ping_server,
            quickplay: None,
            deeplink_notice: None,
            home_friends: Vec::new(),
            social_reachable: false,
            social_error: None,
            home_news: Vec::new(),
            home_news_error: None,
            home_carousel: 0,
            carousel_visible: CAROUSEL_PAGE,
            marker_version: None,
            update_plan: None,
            update_target_version: String::new(),
            mc_root,
            installed_versions: Vec::new(),
            versions: Vec::new(),
            version_menu_open: false,
            profile_menu_open: false,
            profile_chip_rect: None,
            settings_search: String::new(),
            settings_scroll: 0,
            settings_scroll_max: 0,
            focus: None,
            pulse: 0,
            lunar_defaults,
            lunar_found,
            version_chip_rect: None,
            inbox_open: false,
            topbar: None,
            maximized: false,
            hits: Vec::new(),
            layout: None,
            pending: Vec::new(),
        };
        app.reload_accounts();
        app.reload_profiles();
        app.load_servers_initial();
        app.reload_social();
        app.reload_news();
        app.rescan_versions();
        app.reload_marker();
        app
    }

    // -- Day 4 data loading --------------------------------------------------

    fn accounts_path(&self) -> PathBuf {
        ojbs_accounts::lunar::accounts_path(&self.paths.lunar_dir)
    }

    /// Files the AccountManager owns: our store beside launcher.json, Lunar's
    /// store, and the metadata sidecar derived from the store path.
    pub fn account_manager_paths(&self) -> AccountManagerPaths {
        AccountManagerPaths::new(
            self.paths.data_dir.join("accounts.json"),
            Some(self.accounts_path()),
        )
    }

    /// File the drawer's Export JSON writes and Import JSON reads.
    pub fn accounts_export_path(&self) -> PathBuf {
        self.paths.data_dir.join("accounts-export.json")
    }

    fn servers_path(&self) -> PathBuf {
        servers::servers_path(&self.paths.data_dir)
    }

    /// Re-read both stores into merged, safe drawer rows (never token material).
    ///
    /// The manager is reopened on every reload so writes made by the sign-in and
    /// refresh workers are picked up instead of being shadowed by stale memory.
    pub fn reload_accounts(&mut self) {
        match AccountManager::open(self.account_manager_paths()) {
            Ok(manager) => {
                let now = worker::unix_secs_now();
                self.accounts = manager.list(now);
                self.accounts_deadline =
                    manager.next_refresh_deadline(now, DEFAULT_REFRESH_MARGIN_SECS);
                self.account_manager = Some(manager);
                self.accounts_error = None;
            }
            Err(error) => {
                self.accounts.clear();
                self.accounts_deadline = None;
                self.account_manager = None;
                self.accounts_error = Some(format!("No usable account stores: {error}"));
            }
        }
    }

    /// Persist every store through the manager (atomic writes, one backup each),
    /// then reload the rows from disk.
    fn save_accounts(&mut self) -> Result<(), String> {
        let Some(manager) = self.account_manager.as_ref() else {
            return Err(self
                .accounts_error
                .clone()
                .unwrap_or_else(|| "No account store is open.".to_string()));
        };
        manager.save().map_err(|e| e.to_string())?;
        self.reload_accounts();
        Ok(())
    }

    /// One drawer notice, mirrored on the status line.
    fn account_notice(&mut self, tone: Tone, message: String) {
        self.accounts_notice = Some((tone, message.clone()));
        self.set_status("Accounts", message, tone);
    }

    /// Run one manager operation, save on success and report through the
    /// drawer notice. This is the single dispatch path behind the account
    /// actions, so every mutation is persisted by [`AccountManager::save`].
    fn run_account_operation<T>(
        &mut self,
        op: impl FnOnce(&mut AccountManager) -> Result<T, String>,
        report: impl FnOnce(&T) -> (Tone, String),
    ) {
        let result = match self.account_manager.as_mut() {
            Some(manager) => op(manager),
            None => Err(self
                .accounts_error
                .clone()
                .unwrap_or_else(|| "No account store is open.".to_string())),
        };
        match result {
            Ok(value) => {
                let (tone, message) = report(&value);
                match self.save_accounts() {
                    Ok(()) => self.account_notice(tone, message),
                    Err(error) => {
                        self.account_notice(Tone::Error, format!("{message} (not saved: {error})"))
                    }
                }
            }
            Err(error) => self.account_notice(Tone::Error, error),
        }
    }

    /// `Next refresh: …` line: the soonest scheduled deadline, or "due now".
    pub fn refresh_deadline_text(&self, now: u64) -> String {
        match &self.accounts_deadline {
            Some(deadline) if deadline.at <= now => format!(
                "due now · {} expires {} UTC",
                deadline.name,
                accounts::format_utc(deadline.expires_at)
            ),
            Some(deadline) => format!(
                "{} UTC · {} expires {} UTC",
                accounts::format_utc(deadline.at),
                deadline.name,
                accounts::format_utc(deadline.expires_at)
            ),
            None => "nothing scheduled".to_string(),
        }
    }

    /// Re-read Lunar's `profile_manager.json` and summarize every profile. The read-only
    /// summaries feed the tab; the `ProfileStore` beside them is what the write actions use
    /// (it is `None` when the manager file cannot be parsed without risking a rewrite).
    pub fn reload_profiles(&mut self) {
        self.profiles_notice = None;
        let view = profiles::load_profiles(&self.paths.lunar_dir);
        self.profiles = view.profiles;
        self.profiles_error = view.error;
        self.profile_store = ProfileStore::open(&self.paths.lunar_dir).ok();
        if self.profiles.is_empty() {
            self.selected_profile = None;
        } else {
            let keep = self.selected_profile.filter(|i| *i < self.profiles.len());
            self.selected_profile = keep.or_else(|| {
                self.profiles
                    .iter()
                    .position(|p| p.entry.active)
                    .or_else(|| self.profiles.iter().position(|p| p.entry.default))
                    .or(Some(0))
            });
        }
        if self
            .renaming_profile
            .map_or(false, |index| index >= self.profiles.len())
        {
            self.renaming_profile = None;
            if self.focus == Some(Field::ProfileName) {
                self.focus = None;
            }
        }
    }

    fn load_servers_initial(&mut self) {
        let load = servers::load_servers(&self.servers_path());
        self.servers = load.entries;
        self.servers_error = load.error;
        self.selected_server = None;
        self.server_form = ServerForm::default();
    }

    /// `<data_dir>\social.json`; the store's own default path in a normal install.
    fn social_path(&self) -> PathBuf {
        self.paths.data_dir.join(HOME_SOCIAL_FILE)
    }

    /// `<data_dir>\news.json`; never created or written by the launcher.
    fn news_path(&self) -> PathBuf {
        self.paths.data_dir.join(HOME_NEWS_FILE)
    }

    /// Re-read the local social store for the Home friends pane. A missing file
    /// is a fresh store; an unreadable or malformed one leaves placeholder rows
    /// and the error is shown in the pane.
    pub fn reload_social(&mut self) {
        self.home_friends.clear();
        self.social_reachable = false;
        self.social_error = None;
        match SocialStore::load_or_default(&self.social_path()) {
            Ok(store) => {
                self.social_reachable = true;
                let mut friends: Vec<_> = store.friends.iter().collect();
                friends.sort_by(|a, b| {
                    b.is_online()
                        .cmp(&a.is_online())
                        .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
                });
                for friend in friends.into_iter().take(HOME_FRIEND_ROWS) {
                    let name = if friend.name.trim().is_empty() {
                        "Unknown".to_string()
                    } else {
                        friend.name.clone()
                    };
                    self.home_friends.push(FriendRow {
                        name,
                        status: friend.status.as_str().to_string(),
                        online: friend.is_online(),
                        placeholder: false,
                    });
                }
            }
            Err(error) => self.social_error = Some(error.to_string()),
        }
    }

    /// Re-read `<data_dir>\news.json` for the Home news feed. Empty means the
    /// card falls back to the labelled static server ticker.
    pub fn reload_news(&mut self) {
        self.home_news.clear();
        self.home_news_error = None;
        let path = self.news_path();
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(error) => {
                self.home_news_error = Some(format!("{}: {error}", path.display()));
                return;
            }
        };
        match serde_json::from_slice::<serde_json::Value>(&bytes) {
            Ok(root) => match parse_news_posts(&root) {
                Ok(posts) => self.home_news = posts,
                Err(error) => self.home_news_error = Some(format!("{}: {error}", path.display())),
            },
            Err(error) => {
                self.home_news_error = Some(format!("{}: invalid JSON ({error})", path.display()))
            }
        }
    }

    /// Rows the friends pane paints: the store's friends, or two clearly marked
    /// placeholders when there are none.
    fn friend_rows(&self) -> Vec<FriendRow> {
        if !self.home_friends.is_empty() {
            return self.home_friends.clone();
        }
        let status = match &self.social_error {
            Some(error) => format!("store error: {}", clip_chars(error, 40)),
            None => "social.json has no friends".to_string(),
        };
        vec![
            FriendRow {
                name: "No friends yet".to_string(),
                status,
                online: false,
                placeholder: true,
            },
            FriendRow {
                name: "Add friend".to_string(),
                status: "opens the Friends surface".to_string(),
                online: false,
                placeholder: true,
            },
        ]
    }

    /// Source label over the Home news feed: the local file, its error, or the
    /// labelled static fallback.
    fn home_news_tag(&self) -> &'static str {
        if !self.home_news.is_empty() {
            "NEWS.JSON"
        } else if self.home_news_error.is_some() {
            "NEWS ERROR"
        } else {
            "STATIC PREVIEW"
        }
    }

    /// Running-instances pill content from the launch worker state: process
    /// count, selected version, session clock and pid.
    fn running_pill_text(&self) -> Option<(String, COLORREF)> {
        match &self.launch {
            LaunchState::Running { pid, started, .. } => Some((
                running_pill_label(
                    1,
                    &self.config.version_id,
                    started.elapsed().as_secs(),
                    *pid,
                    false,
                ),
                theme::SUCCESS,
            )),
            LaunchState::Exiting { pid, started } => Some((
                running_pill_label(
                    1,
                    &self.config.version_id,
                    started.elapsed().as_secs(),
                    *pid,
                    true,
                ),
                theme::WARNING,
            )),
            _ => None,
        }
    }

    // -- install / update / deep link ---------------------------------------

    /// Install root: the `installDir` override or `%APPDATA%\ojbs`.
    pub fn install_root(&self) -> PathBuf {
        let raw = self.config.install_dir.trim();
        if raw.is_empty() {
            packaging::default_root()
        } else {
            PathBuf::from(raw)
        }
    }

    pub fn marker_path(&self) -> PathBuf {
        self.install_root().join(packaging::MARKER_FILE)
    }

    /// Re-read the installation marker (version shown in Settings).
    pub fn reload_marker(&mut self) {
        self.marker_version = InstallationMarker::load(&self.marker_path())
            .ok()
            .flatten()
            .map(|marker| marker.version);
    }

    /// Quickplay args for the Home play button: the deep-link target when one was dispatched.
    pub fn quickplay_args(&self) -> Vec<String> {
        match &self.quickplay {
            Some(server) => vec![
                "--server".to_string(),
                server.host.clone(),
                "--port".to_string(),
                server.port.to_string(),
            ],
            None => Vec::new(),
        }
    }

    /// Apply the first `ojbs://` argument on the command line (GUI startup).
    pub fn apply_deeplink_arg(&mut self, raw: &str) {
        match deeplink::parse(raw) {
            Ok(link) => self.apply_deeplink(link),
            Err(e) => {
                let message = format!("Invalid ojbs:// link: {e}");
                self.push_log(LogKind::Launcher, format!("[deeplink] {message}"));
                self.deeplink_notice = Some((Tone::Error, message.clone()));
                self.screen = Screen::Home;
                self.set_status("Deep link", message, Tone::Error);
            }
        }
    }

    /// Apply links forwarded by a second instance through the single-instance pipe.
    ///
    /// Returns true when the window should be restored: any forwarded link is worth
    /// bringing the hidden/tray window back, even an invalid one (its error banner is the
    /// point). Empty batch = nothing to do, leave the window alone.
    pub fn apply_forwarded_links(&mut self, links: &[String]) -> bool {
        if links.is_empty() {
            return false;
        }
        for link in links {
            self.apply_deeplink_arg(link);
        }
        true
    }

    /// Pre-fill the screens for a parsed link and name the resolved intent in the banner.
    pub fn apply_deeplink(&mut self, link: DeepLink) {
        let paths = LauncherPaths::at(self.install_root());
        let intent = match deeplink::dispatch(&link, &paths) {
            Ok(intent) => intent,
            Err(e) => {
                let message = format!("Could not dispatch ojbs:// link: {e}");
                self.deeplink_notice = Some((Tone::Error, message.clone()));
                self.screen = Screen::Home;
                self.set_status("Deep link", message, Tone::Error);
                return;
            }
        };
        let (tone, message) = match &link {
            DeepLink::Play { server } => {
                self.quickplay = Some(server.clone());
                self.server_form.address = server.host.clone();
                self.server_form.port = server.port.to_string();
                // If the target is already saved, select it so the Servers tab's Join
                // button uses the same host/port.
                self.selected_server = self.servers.iter().position(|entry| {
                    entry.address.eq_ignore_ascii_case(&server.host)
                        && entry.effective_port() == server.port
                });
                if let Some(index) = self.selected_server {
                    self.server_form = ServerForm::from_entry(&self.servers[index]);
                    self.server_form.address = server.host.clone();
                    self.server_form.port = server.port.to_string();
                }
                (
                    Tone::Ok,
                    format!("Deep link: join {} → {}", server.label(), intent.args.join(" ")),
                )
            }
            DeepLink::Launch { profile } => {
                self.config.profile_name = profile.clone();
                self.persist_config_quiet();
                self.reload_profiles();
                self.selected_profile = self
                    .profiles
                    .iter()
                    .position(|summary| &summary.entry.name == profile);
                (
                    Tone::Info,
                    format!("Deep link: profile \"{profile}\" selected → {}", intent.args.join(" ")),
                )
            }
        };
        self.screen = Screen::Home;
        self.version_menu_open = false;
        self.profile_menu_open = false;
        self.deeplink_notice = Some((tone, message.clone()));
        self.push_log(LogKind::Launcher, format!("[deeplink] {message}"));
        self.set_status("Deep link", message, tone);
    }

    /// Persist config without turning the status line into a Settings result.
    fn persist_config_quiet(&mut self) {
        self.config.sanitize();
        let _ = self.config.save(&self.paths.own);
    }

    /// Offline update check against `updateManifestPath`.
    pub fn check_for_updates(&mut self) {
        let raw = self.config.update_manifest_path.trim().to_string();
        if raw.is_empty() {
            self.update_plan = None;
            self.set_status(
                "Updates",
                "Set updateManifestPath in launcher.json to a local manifest first.",
                Tone::Warn,
            );
            return;
        }
        let manifest = match UpdateManifest::load(Path::new(&raw)) {
            Ok(manifest) => manifest,
            Err(e) => {
                self.update_plan = None;
                self.set_status("Updates", format!("Manifest {raw}: {e}"), Tone::Error);
                return;
            }
        };
        self.reload_marker();
        let marker = InstallationMarker::load(&self.marker_path())
            .ok()
            .flatten()
            .unwrap_or_else(InstallationMarker::empty);
        let root = self.install_root();
        let plan = updater::plan_update(&marker, &manifest, &root);
        let (level, message) =
            integration::update_status(&marker.version, &manifest.version, &plan);
        self.update_target_version = manifest.version.clone();
        self.update_plan = Some(plan);
        self.set_status("Updates", message, tone_from_update(level));
    }

    /// Copy the checked plan from `updateSourceDir` and refresh the installation marker.
    pub fn apply_update(&mut self) {
        let Some(plan) = self.update_plan.clone() else {
            self.set_status("Updates", "Check for updates first.", Tone::Warn);
            return;
        };
        if plan.up_to_date {
            self.set_status("Updates", "Already up to date.", Tone::Ok);
            return;
        }
        if plan.blocked_by_min {
            self.set_status(
                "Updates",
                "Update blocked: installed version is below the manifest minimum; run the installer.",
                Tone::Error,
            );
            return;
        }
        let source = self.config.update_source_dir.trim().to_string();
        if source.is_empty() {
            self.set_status(
                "Updates",
                "Set updateSourceDir in launcher.json to the staged release folder first.",
                Tone::Warn,
            );
            return;
        }
        let root = self.install_root();
        match updater::apply_update(&plan, Path::new(&source), &root) {
            Ok(report) => {
                let marker_path = self.marker_path();
                let previous = InstallationMarker::load(&marker_path)
                    .ok()
                    .flatten()
                    .unwrap_or_else(InstallationMarker::empty);
                let layout = if previous.layout.is_empty() {
                    InstallLayout::new(&root).manifest()
                } else {
                    previous.layout.clone()
                };
                let save = InstallationMarker::now(&self.update_target_version, layout)
                    .save(&marker_path);
                self.reload_marker();
                self.update_plan = None;
                let message = format!(
                    "Applied {} file(s), {} bytes (version {}).{}",
                    report.applied.len(),
                    report.bytes,
                    self.marker_version.clone().unwrap_or_default(),
                    match save {
                        Ok(()) => String::new(),
                        Err(e) => format!(" Marker not updated: {e}"),
                    }
                );
                self.set_status("Updates", message, Tone::Ok);
            }
            Err(e) => {
                self.set_status("Updates", format!("Apply update failed: {e}"), Tone::Error)
            }
        }
    }

    /// Result of the `ojbs://` registration performed by the Win32 layer.
    pub fn note_registration(&mut self, result: Result<(), String>) {
        match result {
            Ok(()) => self.set_status(
                "Protocol",
                r"ojbs:// links registered for this user (HKCU\Software\Classes\ojbs).",
                Tone::Ok,
            ),
            Err(e) => self.set_status("Protocol", format!("Could not register ojbs:// links: {e}"), Tone::Error),
        }
    }

    /// Rescan `%APPDATA%\.minecraft\versions` for the Home dropdown / Settings picker.
    pub fn rescan_versions(&mut self) {
        let mc_root = self.mc_root.clone();
        self.rescan_versions_from(&mc_root);
    }

    /// Same as [`App::rescan_versions`] with an explicit `.minecraft` root (also remembers it
    /// for later rescans; used by tests).
    pub fn rescan_versions_from(&mut self, mc_root: &Path) {
        self.mc_root = mc_root.to_path_buf();
        self.installed_versions = versions::installed_versions(mc_root);
        self.versions = versions::with_current(
            self.installed_versions.clone(),
            &self.config.version_id,
        );
    }

    /// Label for the top-right account chip: offline name, active Lunar account, query or Guest.
    pub fn active_account_label(&self) -> String {
        if self.config.account.mode.trim().eq_ignore_ascii_case("offline") {
            let name = self.config.account.offline_name.trim();
            return if name.is_empty() { "Player" } else { name }.to_string();
        }
        if let Some(active) = self.accounts.iter().find(|a| a.active || a.lunar_active) {
            return active.display_name().to_string();
        }
        let query = self.config.account.query.trim();
        if !query.is_empty() {
            query.to_string()
        } else {
            "Guest".to_string()
        }
    }

    /// Avatar glyph for the Home account widget, taken from the active merged row (or the
    /// offline name). Lunar's `accounts.json` carries no skin texture, so the glyph plus the
    /// extracted auth icon is the closest local avatar source.
    fn home_avatar_glyph(&self) -> String {
        if self.config.account.mode.trim().eq_ignore_ascii_case("offline") {
            return self
                .config
                .account
                .offline_name
                .trim()
                .chars()
                .next()
                .map(|c| c.to_uppercase().collect::<String>())
                .unwrap_or_else(|| "?".to_string());
        }
        self.accounts
            .iter()
            .find(|a| a.active || a.lunar_active)
            .map(account_glyph)
            .unwrap_or_else(|| "?".to_string())
    }

    /// Rank-like tier for the Home account widget: the stored rank metadata when present,
    /// otherwise the source the active row came from, with explicit offline/guest states.
    fn home_account_rank(&self) -> String {
        if self.config.account.mode.trim().eq_ignore_ascii_case("offline") {
            return "OFFLINE".to_string();
        }
        if let Some(active) = self.accounts.iter().find(|a| a.active || a.lunar_active) {
            if let Some(metadata) = &active.metadata {
                let rank = metadata.rank_display_name().trim();
                if !rank.is_empty() && !rank.eq_ignore_ascii_case("none") {
                    return rank.to_uppercase();
                }
            }
            return if active.in_lunar { "LUNAR" } else { "OJBS" }.to_string();
        }
        "GUEST".to_string()
    }

    /// News/ticker lines for Home: live saved-server MOTDs when a ping is cached, otherwise
    /// an explicitly labelled static preview. Returns `(live, lines)`.
    fn home_news_lines(&self) -> (bool, Vec<String>) {
        let mut live = Vec::new();
        for entry in &self.servers {
            if let PingState::Online(status) = self.ping_cache.state(entry) {
                let motd = status.motd_first_line().trim();
                live.push(format!(
                    "{} · {} · {}",
                    entry.name,
                    if motd.is_empty() { "online" } else { motd },
                    status.players_label()
                ));
                if live.len() == 2 {
                    break;
                }
            }
        }
        if !live.is_empty() {
            return (true, live);
        }
        let saved = self.servers.len();
        let first = match &self.servers_error {
            Some(error) => format!("Server feed unavailable · {error}"),
            None if saved == 0 => "No saved servers yet.".to_string(),
            None => format!("Live server feed idle · {saved} saved server(s)."),
        };
        (
            false,
            vec![
                first,
                "Ping from the Servers tab to fill this ticker.".to_string(),
            ],
        )
    }

    // -- refresh worker plumbing ---------------------------------------------

    /// Attach the refresh worker started by `win32.rs` for an `External::StartRefresh`.
    pub fn attach_refresh(&mut self, handle: RefreshHandle) {
        self.refresh = Some(handle);
    }

    fn drop_refresh(&mut self) {
        if let Some(mut handle) = self.refresh.take() {
            accounts::join_bounded(&mut handle, Duration::from_millis(150));
        }
    }

    /// Drain queued refresh events (called on `WM_APP_WAKE`).
    pub fn drain_refresh(&mut self) {
        let mut batch = Vec::new();
        let mut disconnected = false;
        if let Some(handle) = &self.refresh {
            loop {
                match handle.rx.try_recv() {
                    Ok(ev) => batch.push(ev),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for ev in batch {
            self.handle_refresh_event(ev);
        }
        if disconnected && self.refresh.is_some() {
            if let Some(local_id) = self.refreshing.clone() {
                self.handle_refresh_event(RefreshEvent::Done {
                    local_id,
                    ok: false,
                    message: "Refresh failed: worker stopped unexpectedly.".to_string(),
                });
            } else {
                self.drop_refresh();
            }
        }
    }

    fn push_refresh_line(&mut self, line: String) {
        if self.refresh_lines.len() >= REFRESH_LINES_CAP {
            self.refresh_lines.pop_front();
        }
        self.refresh_lines.push_back(line);
    }

    /// Process one refresh worker event. Public so tests can drive it without threads.
    pub fn handle_refresh_event(&mut self, ev: RefreshEvent) {
        match ev {
            RefreshEvent::Progress(line) => {
                self.push_refresh_line(line.clone());
                let stamp = worker::clock_stamp(worker::unix_secs_now());
                self.push_log(LogKind::Launcher, format!("[{stamp}] {line}"));
                self.last_line = Some(format!("[{stamp}] {line}"));
            }
            RefreshEvent::Done {
                local_id,
                ok,
                message,
            } => {
                self.refreshing = None;
                let tone = if ok { Tone::Ok } else { Tone::Error };
                self.accounts_notice = Some((tone, message.clone()));
                self.reload_accounts();
                self.drop_refresh();
                // The worker refreshed Lunar's file; mirror it into our store through
                // the manager so both sides and the metadata sidecar are saved together.
                if ok {
                    self.persist_refreshed_account(&local_id);
                }
                self.set_status("Accounts", message, tone);
                // Refresh due queues several accounts; the worker handles one at a time.
                self.start_next_refresh();
            }
        }
    }

    // -- Microsoft sign-in worker plumbing -----------------------------------

    /// Attach the sign-in worker started by `win32.rs` for an `External::StartSignIn`.
    pub fn attach_sign_in(&mut self, handle: SignInHandle) {
        self.sign_in = Some(handle);
    }

    fn drop_sign_in(&mut self) {
        if let Some(mut handle) = self.sign_in.take() {
            handle.cancel();
            let deadline = Instant::now() + Duration::from_millis(250);
            while !handle.is_finished() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(5));
            }
            if handle.is_finished() {
                handle.join();
            }
        }
    }

    /// Drain queued sign-in events (called on `WM_APP_WAKE`).
    pub fn drain_sign_in(&mut self) {
        let mut batch = Vec::new();
        let mut disconnected = false;
        if let Some(handle) = &self.sign_in {
            loop {
                match handle.rx.try_recv() {
                    Ok(ev) => batch.push(ev),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for ev in batch {
            self.handle_sign_in_event(ev);
        }
        if disconnected && self.sign_in.is_some() {
            self.handle_sign_in_event(SignInEvent::Done {
                ok: false,
                message: "Sign-in worker stopped unexpectedly.".to_string(),
                local_id: None,
            });
        }
    }

    fn push_sign_in_line(&mut self, line: String) {
        if self.sign_in_rows.len() >= SIGN_IN_LINES_CAP {
            self.sign_in_rows.pop_front();
        }
        self.sign_in_rows.push_back(line);
    }

    /// Process one sign-in worker event. Public so tests can drive it without threads.
    pub fn handle_sign_in_event(&mut self, ev: SignInEvent) {
        match ev {
            SignInEvent::Code {
                user_code,
                verification_uri,
                expires_at,
                interval_secs: _,
            } => {
                self.sign_in_rows.retain(|line| !line.starts_with("Enter "));
                self.push_sign_in_line(format!("Enter {user_code} at {verification_uri}"));
                self.push_sign_in_line(format!(
                    "Code expires {} UTC.",
                    accounts::format_utc(expires_at)
                ));
                let msg = format!("To add an account, enter {user_code} at {verification_uri}.");
                self.accounts_notice = Some((Tone::Info, msg.clone()));
                self.set_status("Accounts", msg, Tone::Info);
            }
            SignInEvent::Progress(line) => {
                // Poll ticks repeat the same "waiting" line; keep one row per distinct state.
                if self.sign_in_rows.back() != Some(&line) {
                    self.push_sign_in_line(line.clone());
                }
                let stamp = worker::clock_stamp(worker::unix_secs_now());
                self.push_log(LogKind::Launcher, format!("[{stamp}] {line}"));
                self.last_line = Some(format!("[{stamp}] {line}"));
            }
            SignInEvent::Done {
                ok,
                message,
                local_id: _,
            } => {
                self.push_sign_in_line(message.clone());
                let tone = if ok { Tone::Ok } else { Tone::Error };
                self.accounts_notice = Some((tone, message.clone()));
                self.reload_accounts();
                self.drop_sign_in();
                self.set_status("Accounts", message, tone);
            }
        }
    }

    // -- server ping worker plumbing -----------------------------------------

    /// True while at least one ping thread is running (keeps the pulse timer alive).
    pub fn ping_is_busy(&self) -> bool {
        !self.ping_handles.is_empty()
    }

    /// Start one background ping for a saved server. Already-pinging rows are left alone so
    /// one row never has two threads writing the same cache key.
    fn do_ping_server(&mut self, index: usize) {
        let Some(entry) = self.servers.get(index).cloned() else {
            return;
        };
        if !self.ping_cache.mark_pinging(&entry) {
            self.set_status(
                "Servers",
                format!("{} is already pinging.", entry.address_label()),
                Tone::Info,
            );
            return;
        }
        let address = entry.address.trim().to_string();
        let port = entry.effective_port();
        let ping = self.ping_fn;
        self.ping_handles
            .push(worker::start_ping(index, address, port, ping));
        self.set_status(
            "Servers",
            format!("Pinging {}…", entry.address_label()),
            Tone::Info,
        );
    }

    /// Ping every saved server (one thread per row, already-pinging rows skipped).
    fn do_refresh_server_pings(&mut self) {
        let entries: Vec<(usize, ServerEntry)> = self
            .servers
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, entry)| (index, entry))
            .collect();
        let mut started = 0;
        for (index, entry) in entries {
            if !self.ping_cache.mark_pinging(&entry) {
                continue;
            }
            let address = entry.address.trim().to_string();
            let port = entry.effective_port();
            let ping = self.ping_fn;
            self.ping_handles
                .push(worker::start_ping(index, address, port, ping));
            started += 1;
        }
        if started == 0 {
            self.set_status("Servers", "Every saved server is already pinging.", Tone::Info);
        } else {
            self.set_status(
                "Servers",
                format!("Pinging {started} server(s)…"),
                Tone::Info,
            );
        }
    }

    /// Drain finished ping threads (called from the pulse timer and by tests).
    pub fn drain_pings(&mut self) {
        let mut events = Vec::new();
        let mut i = 0;
        while i < self.ping_handles.len() {
            let mut disconnected = false;
            let mut got_event = false;
            loop {
                match self.ping_handles[i].rx.try_recv() {
                    Ok(event) => {
                        got_event = true;
                        events.push(event);
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
            if disconnected {
                let mut handle = self.ping_handles.remove(i);
                handle.join();
                // A thread that died without reporting (panic) must not leave a row
                // stuck on "pinging..." with its Ping button disabled forever.
                if !got_event {
                    let entry = self
                        .servers
                        .get(handle.index)
                        .filter(|entry| {
                            entry.address.trim().eq_ignore_ascii_case(&handle.address)
                                && entry.effective_port() == handle.port
                        })
                        .cloned();
                    if let Some(entry) = entry {
                        self.ping_cache.invalidate(&entry);
                    }
                }
            } else {
                i += 1;
            }
        }
        for event in events {
            self.apply_ping_event(event);
        }
    }

    /// Store one finished ping on the UI thread. A result for a row that was edited or
    /// removed in the meantime is dropped (its cache key was invalidated already).
    pub fn apply_ping_event(&mut self, event: worker::PingEvent) {
        let entry = self
            .servers
            .get(event.index)
            .filter(|entry| {
                entry.address.trim().eq_ignore_ascii_case(&event.address)
                    && entry.effective_port() == event.port
            })
            .cloned();
        let Some(entry) = entry else {
            return;
        };
        self.favicon_cache
            .remove(&entry.address_label().to_ascii_lowercase());
        let state = self.ping_cache.store(&entry, event.result);
        if let PingState::Online(status) = &state {
            self.servers_notice = Some((
                Tone::Ok,
                format!(
                    "{}: online · {} players · {}",
                    entry.name,
                    status.players_label(),
                    status.latency_label()
                ),
            ));
        } else if let PingState::Offline(error) = &state {
            self.servers_notice = Some((
                Tone::Error,
                format!("{}: offline · {error}", entry.name),
            ));
        }
    }

    fn close_drawer(&mut self) {
        self.drawer_open = false;
        self.accounts_restart_note = None;
        self.accounts_scroll = 0;
        if self.focus == Some(Field::OfflineName) {
            self.focus = None;
        }
    }

    // -- launch state / worker plumbing -------------------------------------

    /// True while a worker or game process is active (Preparing..Exiting).
    pub fn launch_is_busy(&self) -> bool {
        matches!(
            self.launch,
            LaunchState::Preparing { .. }
                | LaunchState::Launching { .. }
                | LaunchState::Running { .. }
                | LaunchState::Exiting { .. }
        )
    }

    /// Play is enabled only when no launch is active.
    pub fn can_play(&self) -> bool {
        matches!(
            self.launch,
            LaunchState::Idle | LaunchState::Exited { .. } | LaunchState::Failed { .. }
        )
    }

    /// 33 ms pulse timer runs while the bar is indeterminate (Preparing / Launching) and
    /// while ping threads are in flight (their results are drained on the tick).
    pub fn needs_pulse_timer(&self) -> bool {
        matches!(self.launch, LaunchState::Preparing { .. } | LaunchState::Launching { .. })
            || self.ping_is_busy()
    }

    /// 1 s clock timer runs while the game is running / stopping.
    pub fn needs_clock_timer(&self) -> bool {
        matches!(self.launch, LaunchState::Running { .. } | LaunchState::Exiting { .. })
    }

    pub fn on_pulse_tick(&mut self) {
        self.pulse = self.pulse.wrapping_add(1);
        self.drain_pings();
    }

    pub fn launch_state_label(&self) -> &'static str {
        match &self.launch {
            LaunchState::Idle => "Idle",
            LaunchState::Preparing { .. } => "Preparing",
            LaunchState::Launching { .. } => "Launching",
            LaunchState::Running { .. } => "Running",
            LaunchState::Exiting { .. } => "Stopping",
            LaunchState::Exited { cancelled: true, .. } => "Stopped",
            LaunchState::Exited { .. } => "Exited",
            LaunchState::Failed { .. } => "Failed",
        }
    }

    /// Attach the worker started by `win32.rs` for an `External::StartLaunch`.
    pub fn attach_worker(&mut self, handle: WorkerHandle) {
        if let Some(mut old) = self.worker.take() {
            old.cancel.store(true, Ordering::SeqCst);
            if old.is_finished() {
                old.join();
            }
        }
        self.worker = Some(handle);
    }

    /// Drain every queued worker event (called on `WM_APP_WAKE`).
    pub fn drain_worker(&mut self) {
        let mut batch = Vec::new();
        let mut disconnected = false;
        if let Some(w) = &self.worker {
            loop {
                match w.rx.try_recv() {
                    Ok(ev) => batch.push(ev),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for ev in batch {
            self.handle_worker_event(ev);
        }
        if disconnected && self.worker.is_some() {
            if self.launch_is_busy() {
                let stage = self.current_stage();
                self.handle_worker_event(WorkerEvent::Failed {
                    stage,
                    message: "launch worker stopped unexpectedly".to_string(),
                });
            } else {
                self.finish_worker();
            }
        }
    }

    fn current_stage(&self) -> Stage {
        match &self.launch {
            LaunchState::Preparing { stage, .. } | LaunchState::Failed { stage, .. } => *stage,
            LaunchState::Launching { .. } => Stage::Spawn,
            _ => Stage::Account,
        }
    }

    fn finish_worker(&mut self) {
        if let Some(mut w) = self.worker.take() {
            // Terminal events are the worker's last action; bounded join keeps the UI safe.
            let deadline = Instant::now() + Duration::from_millis(500);
            while !w.is_finished() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(5));
            }
            if w.is_finished() {
                w.join();
            }
        }
    }

    /// Request Stop/Cancel and wait (bounded) for the worker on window close.
    pub fn cancel_for_shutdown(&mut self) {
        if let Some(w) = &self.worker {
            w.cancel.store(true, Ordering::SeqCst);
        }
    }

    pub fn wait_worker(&mut self, timeout: Duration) {
        let Some(mut w) = self.worker.take() else {
            return;
        };
        let deadline = Instant::now() + timeout;
        while !w.is_finished() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        if w.is_finished() {
            w.join();
        }
    }

    /// Process one worker event. Public so tests can drive the state machine without threads.
    pub fn handle_worker_event(&mut self, ev: WorkerEvent) {
        match ev {
            WorkerEvent::Stage(stage) => self.apply_stage(stage),
            WorkerEvent::Progress { done, total } => self.apply_progress(done, total),
            WorkerEvent::Log(line) => {
                let effects = worker::parse_log_line(&line);
                if let Some(stage) = effects.stage {
                    self.apply_stage(stage);
                }
                if let Some((done, total)) = effects.progress {
                    self.apply_progress(done, total);
                }
                self.push_log(LogKind::Launcher, line.clone());
                self.last_line = Some(line);
            }
            WorkerEvent::Spawned { pid, java } => {
                let started = Instant::now();
                if self.cancel_requested || matches!(self.launch, LaunchState::Exiting { .. }) {
                    self.launch = LaunchState::Exiting { pid, started };
                } else {
                    self.launch = LaunchState::Running { pid, java, started };
                    let action = AfterLaunch::from_config(&self.config.after_launch);
                    if action != AfterLaunch::Keep {
                        self.pending.push(External::AfterLaunch(action));
                    }
                }
                self.refresh_status();
            }
            WorkerEvent::GameLine { stream, line } => {
                let (kind, text) = match stream {
                    Stream::Stdout => (LogKind::GameOut, format!("[game] {line}")),
                    Stream::Stderr => (LogKind::GameErr, format!("[game:err] {line}")),
                };
                self.push_log(kind, text.clone());
                self.last_line = Some(text);
            }
            WorkerEvent::Exited { code, secs } => {
                let cancelled =
                    self.cancel_requested || matches!(self.launch, LaunchState::Exiting { .. });
                self.launch = LaunchState::Exited {
                    code,
                    secs,
                    cancelled,
                };
                self.cancel_requested = false;
                self.refresh_status();
                self.finish_worker();
            }
            WorkerEvent::Failed { stage, message } => {
                let tail: Vec<String> = self
                    .logs
                    .iter()
                    .rev()
                    .take(TAIL_LINES)
                    .rev()
                    .map(|e| e.text.clone())
                    .collect();
                self.launch = LaunchState::Failed {
                    stage,
                    message,
                    tail,
                };
                self.cancel_requested = false;
                self.refresh_status();
                self.finish_worker();
            }
            WorkerEvent::Cancelled { stage: _ } => {
                let secs = match &self.launch {
                    LaunchState::Preparing { started, .. } | LaunchState::Launching { started } => {
                        started.elapsed().as_secs_f32()
                    }
                    LaunchState::Running { started, .. } | LaunchState::Exiting { started, .. } => {
                        started.elapsed().as_secs_f32()
                    }
                    _ => 0.0,
                };
                self.launch = LaunchState::Exited {
                    code: None,
                    secs,
                    cancelled: true,
                };
                self.cancel_requested = false;
                self.refresh_status();
                self.finish_worker();
            }
        }
    }

    fn apply_stage(&mut self, stage: Stage) {
        match &mut self.launch {
            LaunchState::Preparing {
                stage: current,
                progress,
                ..
            } => {
                if stage == Stage::Spawn {
                    self.launch = LaunchState::Launching {
                        started: Instant::now(),
                    };
                } else if *current != stage {
                    *current = stage;
                    *progress = None;
                }
            }
            LaunchState::Idle | LaunchState::Exited { .. } | LaunchState::Failed { .. } => {
                if stage == Stage::Spawn {
                    self.launch = LaunchState::Launching {
                        started: Instant::now(),
                    };
                } else {
                    self.launch = LaunchState::Preparing {
                        stage,
                        progress: None,
                        started: Instant::now(),
                    };
                }
            }
            _ => {}
        }
        self.refresh_status();
    }

    fn apply_progress(&mut self, done: u64, total: u64) {
        if let LaunchState::Preparing { progress, .. } = &mut self.launch {
            *progress = Some((done, total));
            self.refresh_status();
        }
    }

    fn push_log(&mut self, kind: LogKind, text: String) {
        if self.logs.len() >= LOG_CAP {
            self.logs.pop_front();
        }
        self.logs.push_back(LogEntry { kind, text });
    }

    /// Filtered log lines for the Logs tab (and tests): source chip plus search text.
    /// The search is a case-insensitive substring, or the [`LogPattern`] dialect when
    /// `logRegex` is on.
    pub fn filtered_logs(&self) -> Vec<&LogEntry> {
        let needle = self.config.log_search.trim();
        let pattern = (self.config.log_regex && !needle.is_empty())
            .then(|| LogPattern::parse(needle));
        self.logs
            .iter()
            .filter(|e| self.log_filter.matches(e.kind))
            .filter(|e| match &pattern {
                Some(pattern) => pattern.matches(&e.text),
                None => contains_ignore_case(&e.text, needle),
            })
            .collect()
    }

    fn refresh_status(&mut self) {
        if self.cancel_requested && self.launch_is_busy() {
            self.status_title = "Cancelling";
            self.status = match &self.launch {
                LaunchState::Running { pid, .. } | LaunchState::Exiting { pid, .. } => {
                    format!("Terminating game pid {pid}…")
                }
                _ => "Stopping after the current step…".to_string(),
            };
            self.status_tone = Tone::Warn;
            return;
        }
        let (title, msg, tone) = match &self.launch {
            LaunchState::Idle => (
                "Idle",
                "Ready. Press Play to launch Minecraft 1.8.9.".to_string(),
                Tone::Idle,
            ),
            LaunchState::Preparing { stage, progress, .. } => (
                "Preparing",
                stage_status_line(*stage, *progress),
                Tone::Info,
            ),
            LaunchState::Launching { .. } => (
                "Launching",
                "Spawn — starting the JVM…".to_string(),
                Tone::Info,
            ),
            LaunchState::Running { pid, java, .. } => (
                "Running",
                format!("Game running (pid {pid}) — {}", short_java(java)),
                Tone::Ok,
            ),
            LaunchState::Exiting { pid, .. } => (
                "Stopping",
                format!("Terminating game (pid {pid})…"),
                Tone::Warn,
            ),
            LaunchState::Exited {
                code,
                secs,
                cancelled,
            } => {
                if *cancelled {
                    ("Stopped", format!("Launch stopped after {secs:.1}s."), Tone::Info)
                } else if *code == Some(0) {
                    (
                        "Exited",
                        format!("Game closed after {secs:.1}s (exit code 0)."),
                        Tone::Idle,
                    )
                } else {
                    let code_text = code
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "unknown".to_string());
                    (
                        "Exited",
                        format!("Game exited with code {code_text} after {secs:.1}s."),
                        Tone::Warn,
                    )
                }
            }
            LaunchState::Failed { stage, message, .. } => (
                "Failed",
                format!("{}: {message}", stage.label()),
                Tone::Error,
            ),
        };
        self.status_title = title;
        self.status = msg;
        self.status_tone = tone;
    }

    fn request_stop(&mut self) {
        let running = match &self.launch {
            LaunchState::Running { pid, started, .. } => Some((*pid, *started)),
            _ => None,
        };
        if let Some((pid, started)) = running {
            if let Some(w) = &self.worker {
                w.cancel.store(true, Ordering::SeqCst);
            }
            self.cancel_requested = true;
            self.launch = LaunchState::Exiting { pid, started };
            self.refresh_status();
            return;
        }
        if matches!(self.launch, LaunchState::Preparing { .. } | LaunchState::Launching { .. }) {
            if self.cancel_requested {
                return;
            }
            self.cancel_requested = true;
            if let Some(w) = &self.worker {
                w.cancel.store(true, Ordering::SeqCst);
            }
            self.refresh_status();
        }
    }

    fn start_launch_job(&mut self, extra_game_args: Vec<String>) {
        if !self.can_play() {
            return;
        }
        let mut cfg = self.config.clone();
        cfg.sanitize();
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let mut job = LaunchJob::from_config(cfg, self.paths.clone(), exe_dir);
        job.lunar_memory_mb = self.lunar_defaults.allocated_memory_mb;
        job.extra_game_args = extra_game_args;
        self.launch = LaunchState::Preparing {
            stage: Stage::Account,
            progress: None,
            started: Instant::now(),
        };
        self.cancel_requested = false;
        self.last_line = None;
        // The Logs tab is per launch; previous sessions stay on disk as launcher-*.log.
        self.logs.clear();
        self.version_menu_open = false;
        self.refresh_status();
        self.pending.push(External::StartLaunch(Box::new(job)));
    }

    fn account_summary(&self) -> String {
        let mode = self.config.account.mode.trim().to_ascii_lowercase();
        if mode == "offline" {
            format!("offline:{}", self.config.account.offline_name.trim())
        } else {
            let query = self.config.account.query.trim();
            if query.is_empty() {
                "lunar:active".to_string()
            } else {
                format!("lunar:{query}")
            }
        }
    }

    /// Classic "Copy info" block for the failure card: environment, state, error and the last
    /// 15 log lines. Never includes account tokens.
    pub fn build_copy_info(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("{} — launch report\n", theme::VERSION_LABEL));
        out.push_str(&format!("state: {}\n", self.launch_state_label()));
        out.push_str(&format!("os: windows ({})\n", std::env::consts::ARCH));
        out.push_str(&format!("version: {}\n", self.config.version_id));
        out.push_str(&format!("profile: {}\n", self.config.profile_name));
        out.push_str(&format!("heap: {} MB\n", self.effective_memory_mb()));
        out.push_str(&format!("gameDir: {}\n", self.config.effective_game_dir()));
        out.push_str(&format!("account: {}\n", self.account_summary()));
        out.push_str(&format!("logs: {}\n", self.paths.logs_dir.display()));
        match &self.launch {
            LaunchState::Failed {
                stage,
                message,
                tail,
            } => {
                out.push_str(&format!("stage: {}\n", stage.label()));
                out.push_str(&format!("error: {message}\n"));
                out.push_str(&format!("last {} log lines:\n", tail.len()));
                for line in tail {
                    out.push_str("  ");
                    out.push_str(line);
                    out.push('\n');
                }
            }
            LaunchState::Exited {
                code,
                secs,
                cancelled,
            } => {
                let code_text = code
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "unknown".to_string());
                out.push_str(&format!(
                    "exit: {code_text} after {secs:.1}s{}\n",
                    if *cancelled { " (stopped by user)" } else { "" }
                ));
            }
            LaunchState::Running { pid, java, .. } => {
                out.push_str(&format!("pid: {pid}\njava: {java}\n"));
            }
            LaunchState::Preparing {
                stage, progress, ..
            } => {
                out.push_str(&format!("stage: {}\n", stage.label()));
                if let Some((done, total)) = progress {
                    out.push_str(&format!("progress: {done}/{total}\n"));
                }
            }
            _ => {}
        }
        if let Some(last) = &self.last_line {
            out.push_str(&format!("last line: {last}\n"));
        }
        out
    }

    // -- external effects ---------------------------------------------------

    pub fn take_external(&mut self) -> Vec<External> {
        std::mem::take(&mut self.pending)
    }

    pub fn set_error(&mut self, message: impl Into<String>) {
        self.status_title = "Error";
        self.status = message.into();
        self.status_tone = Tone::Error;
    }

    fn set_status(&mut self, title: &'static str, message: impl Into<String>, tone: Tone) {
        self.status_title = title;
        self.status = message.into();
        self.status_tone = tone;
    }

    // -- text fields / keyboard ---------------------------------------------

    fn field_text(&self, field: Field) -> &str {
        match field {
            Field::OfflineName => &self.offline_input,
            Field::ServerName => &self.server_form.name,
            Field::ServerAddress => &self.server_form.address,
            Field::ServerPort => &self.server_form.port,
            Field::ServerNote => &self.server_form.note,
            Field::ServerSearch => &self.server_search,
            Field::ExtraJvmArgs => &self.config.extra_jvm_args,
            Field::ProfileName => &self.profile_name_input,
            Field::ProfileSettingKey => &self.profile_setting_key,
            Field::ProfileSettingValue => &self.profile_setting_value,
            Field::SettingsSearch => &self.settings_search,
            Field::GameDir => &self.config.game_dir,
            Field::JavaPath => &self.config.java.path,
            Field::UpdateChannel => &self.config.update_channel,
            Field::LogSearch => &self.config.log_search,
            Field::ProfileExtraJvmArgs => &self.profile_extra_args_input,
            Field::LunarImportSource => &self.lunar_import_source,
        }
    }

    fn field_text_mut(&mut self, field: Field) -> &mut String {
        match field {
            Field::OfflineName => &mut self.offline_input,
            Field::ServerName => &mut self.server_form.name,
            Field::ServerAddress => &mut self.server_form.address,
            Field::ServerPort => &mut self.server_form.port,
            Field::ServerNote => &mut self.server_form.note,
            Field::ServerSearch => &mut self.server_search,
            Field::ExtraJvmArgs => &mut self.config.extra_jvm_args,
            Field::ProfileName => &mut self.profile_name_input,
            Field::ProfileSettingKey => &mut self.profile_setting_key,
            Field::ProfileSettingValue => &mut self.profile_setting_value,
            Field::SettingsSearch => &mut self.settings_search,
            Field::GameDir => &mut self.config.game_dir,
            Field::JavaPath => &mut self.config.java.path,
            Field::UpdateChannel => &mut self.config.update_channel,
            Field::LogSearch => &mut self.config.log_search,
            Field::ProfileExtraJvmArgs => &mut self.profile_extra_args_input,
            Field::LunarImportSource => &mut self.lunar_import_source,
        }
    }

    /// Printable character typed while a field is focused. Returns true when repaint is needed.
    pub fn on_char(&mut self, code: u32) -> bool {
        let Some(field) = self.focus else {
            return false;
        };
        let Some(ch) = char::from_u32(code) else {
            return false;
        };
        if ch.is_control() {
            return false;
        }
        if field == Field::SettingsSearch {
            self.settings_scroll = 0;
        }
        if field == Field::ServerSearch {
            self.server_scroll = 0;
        }
        let max = field.max_len();
        let text = self.field_text_mut(field);
        if text.chars().count() >= max {
            return false;
        }
        text.push(ch);
        true
    }

    /// Special key (`VK_BACK`, `VK_TAB`, `VK_RETURN`, `VK_ESCAPE`). Returns true when handled.
    pub fn on_key_down(&mut self, vk: u32) -> bool {
        const VK_BACK: u32 = 0x08;
        const VK_TAB: u32 = 0x09;
        const VK_RETURN: u32 = 0x0D;
        const VK_ESCAPE: u32 = 0x1B;
        const VK_APPS: u32 = 0x5D;
        match vk {
            VK_ESCAPE => {
                if self.server_menu.take().is_some() {
                    return true;
                }
                if self.version_menu_open {
                    self.version_menu_open = false;
                    return true;
                }
                if self.drawer_open {
                    self.close_drawer();
                    self.hover = None;
                    self.pressed = None;
                    return true;
                }
                if self.inbox_open {
                    self.inbox_open = false;
                    return true;
                }
                if self.renaming_profile.take().is_some() {
                    self.focus = None;
                    return true;
                }
                if self.lunar_import_preview.take().is_some() {
                    self.lunar_import_source_used = None;
                    if self.focus == Some(Field::LunarImportSource) {
                        self.focus = None;
                    }
                    return true;
                }
                self.focus.take().is_some()
            }
            VK_BACK => {
                if let Some(field) = self.focus {
                    if field == Field::SettingsSearch {
                        self.settings_scroll = 0;
                    }
                    if field == Field::ServerSearch {
                        self.server_scroll = 0;
                    }
                    self.field_text_mut(field).pop();
                    true
                } else {
                    false
                }
            }
            VK_TAB => {
                if let Some(field) = self.focus {
                    self.focus = Some(field.next());
                    true
                } else {
                    false
                }
            }
            VK_RETURN => {
                if let Some(field) = self.focus {
                    match field {
                        Field::OfflineName => self.perform(Action::UseOffline),
                        Field::ServerName
                        | Field::ServerAddress
                        | Field::ServerPort
                        | Field::ServerNote => self.perform(Action::SaveServer),
                        Field::ExtraJvmArgs
                        | Field::GameDir
                        | Field::JavaPath
                        | Field::UpdateChannel
                        | Field::LogSearch
                        | Field::SettingsSearch => self.persist_config_quiet(),
                        Field::ServerSearch => {}
                        Field::ProfileName => self.commit_profile_rename(),
                        Field::ProfileExtraJvmArgs => self.commit_profile_extra_args(),
                        Field::LunarImportSource => self.perform(Action::PreviewLunarImport),
                        Field::ProfileSettingKey | Field::ProfileSettingValue => {}
                    }
                    true
                } else {
                    false
                }
            }
            VK_APPS => {
                if self.screen != Screen::Servers {
                    return false;
                }
                if self.server_menu.take().is_some() {
                    return true;
                }
                let target = self.selected_server.or_else(|| {
                    self.server_row_rects.first().map(|(index, _)| *index)
                });
                if let Some(index) = target {
                    let anchor = self
                        .server_row_rects
                        .iter()
                        .find(|(row, _)| *row == index)
                        .map(|(_, rect)| (rect.x + rect.w / 2, rect.y + rect.h / 2))
                        .unwrap_or((0, 0));
                    self.server_menu = Some(ServerMenu {
                        index,
                        x: anchor.0,
                        y: anchor.1,
                    });
                }
                true
            }
            _ => false,
        }
    }

    /// Cursor style for the hovered hit region.
    pub fn cursor_style(&self) -> CursorStyle {
        match self.hover {
            Some(Action::FocusField(_)) => CursorStyle::IBeam,
            Some(_) => CursorStyle::Hand,
            None => CursorStyle::Arrow,
        }
    }

    fn persist_config(&mut self) -> Result<(), String> {
        self.config.sanitize();
        self.config
            .save(&self.paths.own)
            .map_err(|e| format!("Could not save {}: {e}", self.paths.own.display()))
    }

    fn set_version(&mut self, version: String) {
        if self.config.version_id != version {
            self.config.version_id = version.clone();
            match self.persist_config() {
                Ok(()) => self.set_status(
                    "Version",
                    format!("Version set to {version}. Launch validates the manifest on Play."),
                    Tone::Ok,
                ),
                Err(e) => self.set_error(e),
            }
        }
        self.version_menu_open = false;
        self.rescan_versions();
    }

    // -- input --------------------------------------------------------------

    fn action_at(&self, x: i32, y: i32) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(x, y))
            .map(|h| h.action.clone())
    }

    /// True when a registered control covers this client point. The frameless
    /// hit test asks this so topbar buttons stay clickable while the rest of
    /// the topbar drags the window.
    pub fn has_action_at(&self, x: i32, y: i32) -> bool {
        self.action_at(x, y).is_some()
    }

    /// Cursor kind at a client pixel: true when over a clickable region.
    pub fn wants_hand_cursor(&self) -> bool {
        self.hover.is_some()
    }

    pub fn on_mouse_move(&mut self, x: i32, y: i32) -> bool {
        let now = self.action_at(x, y);
        if now != self.hover {
            self.hover = now;
            return true;
        }
        false
    }

    pub fn on_mouse_leave(&mut self) -> bool {
        if self.hover.is_some() {
            self.hover = None;
            return true;
        }
        false
    }

    pub fn on_mouse_down(&mut self, x: i32, y: i32) -> bool {
        let hit = self.action_at(x, y);
        let mut changed = hit != self.pressed || hit != self.hover;
        if self.inbox_open && hit != Some(Action::ToggleInbox) {
            self.inbox_open = false;
            changed = true;
        }
        self.pressed = hit.clone();
        self.hover = hit;
        changed
    }

    pub fn on_mouse_up(&mut self, x: i32, y: i32) -> bool {
        let pressed = self.pressed.take();
        let now = self.action_at(x, y);
        self.hover = now.clone();
        if let (Some(a), Some(b)) = (pressed, now) {
            if a == b {
                self.perform(b);
            }
        }
        true
    }

    /// Right click on a Servers row opens its context menu.
    ///
    /// `win32.rs` forwards only left clicks today, so the live trigger in this
    /// build is the Apps key (`on_key_down(0x5D)`); this entry point is what a
    /// `WM_RBUTTONUP` forward would call.
    pub fn on_right_mouse_up(&mut self, x: i32, y: i32) -> bool {
        if self.screen != Screen::Servers {
            return false;
        }
        let hit = self
            .server_row_rects
            .iter()
            .find(|(_, rect)| rect.contains(x, y))
            .map(|(index, _)| *index);
        match hit {
            Some(index) => {
                self.selected_server = Some(index);
                self.server_menu = Some(ServerMenu { index, x, y });
                true
            }
            None => self.server_menu.take().is_some(),
        }
    }


    /// Returns true when the offset changed and the frame needs repainting.
    pub fn on_mouse_wheel(&mut self, wheel_delta: i32) -> bool {
        const WHEEL_DELTA: i32 = 120;
        let notches = wheel_delta / WHEEL_DELTA;
        if notches == 0 {
            return false;
        }
        if self.drawer_open {
            let next = (self.accounts_scroll - notches * ACCOUNTS_SCROLL_STEP)
                .clamp(0, self.accounts_scroll_max.max(0));
            if next == self.accounts_scroll {
                return false;
            }
            self.accounts_scroll = next;
            return true;
        }
        if self.screen == Screen::Servers {
            let next = (self.server_scroll as i32 - notches)
                .clamp(0, self.server_scroll_max as i32) as usize;
            if next == self.server_scroll {
                return false;
            }
            self.server_scroll = next;
            return true;
        }
        if self.screen == Screen::Settings {
            let next = (self.settings_scroll - notches * SETTINGS_SCROLL_STEP)
                .clamp(0, self.settings_scroll_max);
            if next == self.settings_scroll {
                return false;
            }
            self.settings_scroll = next;
            return true;
        }
        false
    }

    /// Run a click action. Public so tests can drive it without a window.
    pub fn perform(&mut self, action: Action) {
        if !matches!(
            &action,
            Action::OpenServerMenu(_)
                | Action::CloseServerMenu
                | Action::ServerMenuJoin(_)
                | Action::ServerMenuEdit(_)
                | Action::ServerMenuRemove(_)
                | Action::ServerMenuRefresh(_)
        ) {
            self.server_menu = None;
        }
        if !matches!(&action, Action::FocusField(_)) {
            let commit_config = matches!(
                self.focus,
                Some(
                    Field::ExtraJvmArgs
                        | Field::GameDir
                        | Field::JavaPath
                        | Field::UpdateChannel
                        | Field::LogSearch
                        | Field::SettingsSearch
                )
            );
            let commit_profile_args = self.focus == Some(Field::ProfileExtraJvmArgs);
            self.focus = None;
            if commit_config {
                self.persist_config_quiet();
            }
            if commit_profile_args {
                self.commit_profile_extra_args();
            }
        }
        match action {
            Action::Nav(screen) => {
                self.screen = screen;
                self.hover = None;
                self.pressed = None;
                self.version_menu_open = false;
                self.profile_menu_open = false;
                self.lunar_import_preview = None;
                self.lunar_import_source_used = None;
                if matches!(screen, Screen::Home | Screen::Settings) {
                    self.rescan_versions();
                }
                if screen == Screen::Home {
                    self.reload_social();
                    self.reload_news();
                }
                if screen == Screen::Profiles {
                    self.reload_profiles();
                }
            }
            Action::GoSettings => {
                self.screen = Screen::Settings;
                self.hover = None;
                self.pressed = None;
                self.version_menu_open = false;
                self.profile_menu_open = false;
                self.rescan_versions();
            }
            Action::Play => self.start_launch_job(self.quickplay_args()),
            Action::CancelLaunch => self.request_stop(),
            Action::CopyInfo => {
                let text = self.build_copy_info();
                self.pending.push(External::CopyText(text));
                if !matches!(self.launch, LaunchState::Failed { .. }) {
                    self.set_status("Copied", "Launch info copied to the clipboard.", Tone::Ok);
                }
            }
            Action::LogFilter(filter) => self.log_filter = filter,
            // -- version picker ---------------------------------------------
            Action::VersionChip => {
                self.rescan_versions();
                self.version_menu_open = !self.version_menu_open;
                self.profile_menu_open = false;
                self.focus = None;
            }
            Action::DismissVersionMenu => self.version_menu_open = false,
            Action::ProfileChip => {
                self.reload_profiles();
                self.profile_menu_open = !self.profile_menu_open;
                self.version_menu_open = false;
                self.focus = None;
            }
            Action::DismissProfileMenu => self.profile_menu_open = false,
            Action::SelectVersion(index) => {
                if let Some(version) = self.versions.get(index).cloned() {
                    self.set_version(version);
                }
            }
            Action::VersionPrev | Action::VersionNext => {
                self.rescan_versions();
                let delta = if matches!(action, Action::VersionPrev) { -1 } else { 1 };
                if let Some(next) =
                    versions::step_version(&self.versions, &self.config.version_id, delta)
                {
                    self.set_version(next);
                }
            }
            // -- accounts drawer --------------------------------------------
            Action::AccountChip => {
                if self.drawer_open {
                    self.close_drawer();
                } else {
                    self.drawer_open = true;
                    self.version_menu_open = false;
                    self.profile_menu_open = false;
                    self.reload_accounts();
                    self.accounts_restart_note = None;
                    self.focus = None;
                }
            }
            Action::CloseDrawer | Action::DrawerDismiss => {
                self.close_drawer();
                self.hover = None;
                self.pressed = None;
            }
            Action::SwitchAccount(index) => self.do_switch_account(index),
            Action::RefreshAccount(index) => self.do_refresh_account(index),
            Action::RemoveAccount(index) => self.do_remove_account(index),
            Action::RefreshDueAccounts => self.do_refresh_due(),
            Action::ImportLunarAccounts => self.do_import_lunar_accounts(),
            Action::AddFromAltManager => self.do_add_from_alt_manager(),
            Action::ExportAccountsJson => self.do_export_accounts_json(),
            Action::ImportAccountsJson => self.do_import_accounts_json(),
            Action::AddMicrosoftAccount => self.do_add_microsoft_account(),
            Action::CancelSignIn => self.do_cancel_sign_in(),
            Action::ReloadAccounts => {
                self.reload_accounts();
                let msg = match &self.accounts_error {
                    Some(e) => e.clone(),
                    None => format!(
                        "Reloaded {} account(s) from {}.",
                        self.accounts.len(),
                        self.accounts_path().display()
                    ),
                };
                let tone = if self.accounts_error.is_some() {
                    Tone::Error
                } else {
                    Tone::Info
                };
                self.accounts_notice = Some((tone, msg.clone()));
                self.set_status("Accounts", msg, tone);
            }
            Action::FocusField(field) => {
                self.focus = Some(field);
            }
            Action::UseOffline => self.do_use_offline(),
            // -- profiles tab -----------------------------------------------
            Action::SelectProfile(index) => {
                if index < self.profiles.len() {
                    self.selected_profile = Some(index);
                    self.profile_extra_args_input = self
                        .selected_profile_override()
                        .and_then(|options| options.extra_jvm_args.clone())
                        .unwrap_or_default();
                    if self.renaming_profile != Some(index) {
                        self.renaming_profile = None;
                        if self.focus == Some(Field::ProfileName) {
                            self.focus = None;
                        }
                    }
                }
            }
            Action::ReloadProfiles => {
                self.lunar_import_preview = None;
                self.lunar_import_source_used = None;
                self.reload_profiles();
                let msg = match &self.profiles_error {
                    Some(e) => e.clone(),
                    None => format!("Reloaded {} Lunar profile(s) (read-only).", self.profiles.len()),
                };
                let tone = if self.profiles_error.is_some() {
                    Tone::Warn
                } else {
                    Tone::Info
                };
                self.set_status("Profiles", msg, tone);
            }
            Action::UseProfile(index) => {
                self.profile_menu_open = false;
                self.do_use_profile(index);
            }
            Action::OpenProfileFolder(index) => self.do_open_profile_folder(index),
            Action::CreateProfile => self.do_create_profile(),
            Action::DuplicateProfile(index) => self.do_duplicate_profile(index),
            Action::RenameProfile(index) => self.do_rename_profile(index),
            Action::DeleteProfile(index) => self.do_delete_profile(index),
            Action::SetProfileIcon(index, icon, server) => {
                self.do_set_profile_icon(index, &icon, &server)
            }
            Action::EditProfileSetting(index, file, key, value) => {
                self.do_edit_profile_setting(index, &file, &key, value)
            }
            Action::SelectProfileSettingFile(file) => {
                self.profile_setting_file = file.min(profiles::PROFILE_SETTING_FILES.len() - 1)
            }
            Action::PreviewLunarImport => self.do_preview_lunar_import(),
            Action::ConfirmLunarImport => self.do_confirm_lunar_import(),
            Action::CancelLunarImport => self.do_cancel_lunar_import(),
            // -- servers tab -------------------------------------------------
            Action::SelectServer(index) => self.do_select_server(index),
            Action::PingServer(index) => self.do_ping_server(index),
            Action::RefreshServerPings => self.do_refresh_server_pings(),
            Action::CycleServerSort => {
                self.server_sort = self.server_sort.next();
                self.server_scroll = 0;
            }
            Action::OpenServerMenu(index) => {
                self.do_select_server(index);
                self.server_menu = Some(ServerMenu { index, x: 0, y: 0 });
            }
            Action::CloseServerMenu => self.server_menu = None,
            Action::ServerMenuJoin(index) => {
                self.server_menu = None;
                self.do_join_server(index);
            }
            Action::ServerMenuEdit(index) => {
                self.server_menu = None;
                self.do_select_server(index);
                self.focus = Some(Field::ServerName);
            }
            Action::ServerMenuRemove(index) => {
                self.server_menu = None;
                self.do_select_server(index);
                self.do_remove_server();
            }
            Action::ServerMenuRefresh(index) => {
                self.server_menu = None;
                self.do_ping_server(index);
            }
            Action::NewServer => {
                self.selected_server = None;
                self.server_form = ServerForm::default();
                self.focus = None;
            }
            Action::SaveServer => self.do_save_server(),
            Action::RemoveServer => self.do_remove_server(),
            Action::JoinServer(index) => self.do_join_server(index),
            // -- settings ----------------------------------------------------
            Action::MemoryDown => self.step_memory(-(MEMORY_STEP_MB as i32)),
            Action::MemoryUp => self.step_memory(MEMORY_STEP_MB as i32),
            Action::ResolutionWidthDown => self.step_resolution_width(-(GAME_RES_STEP as i32)),
            Action::ResolutionWidthUp => self.step_resolution_width(GAME_RES_STEP as i32),
            Action::ResolutionHeightDown => self.step_resolution_height(-(GAME_RES_STEP as i32)),
            Action::ResolutionHeightUp => self.step_resolution_height(GAME_RES_STEP as i32),
            Action::ToggleFullscreen => {
                self.config.resolution.fullscreen = !self.config.resolution.fullscreen;
                let on = self.config.resolution.fullscreen;
                self.persist(&format!("Fullscreen {}.", if on { "on" } else { "off" }));
            }
            Action::ToggleIsolateVersions => {
                self.config.isolate_versions = !self.config.isolate_versions;
                let on = self.config.isolate_versions;
                self.persist(&format!(
                    "Version isolation {}.",
                    if on { "on (game dir under versions\\<version>)" } else { "off" }
                ));
            }
            Action::ToggleProfileOptions => self.toggle_profile_options(),
            Action::ResetFromLunar => {
                self.config.memory_mb = None;
                self.config.game_dir = self
                    .lunar_defaults
                    .game_directory
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.config.sanitize();
                self.persist("Memory and game directory reset from Lunar defaults.");
            }
            Action::OpenDataFolder => {
                let dir = self.paths.data_dir.clone();
                self.open_folder(dir, "Data folder");
            }
            Action::OpenLogsFolder => {
                let dir = self.paths.logs_dir.clone();
                self.open_folder(dir, "Logs folder");
            }
            Action::OpenLunarFolder => {
                let dir = self.paths.lunar_dir.clone();
                if self.lunar_found {
                    self.pending.push(External::OpenPath(dir.clone()));
                    self.set_status(
                        "Launcher",
                        format!("Opened {} (read-only).", dir.display()),
                        Tone::Info,
                    );
                } else {
                    self.set_status(
                        "Launcher",
                        format!("Lunar folder not found at {}.", dir.display()),
                        Tone::Error,
                    );
                }
            }
            Action::OpenInstallFolder => {
                let dir = self.install_root();
                self.open_folder(dir, "Install folder");
            }
            Action::CheckUpdates => self.check_for_updates(),
            Action::ApplyUpdate => self.apply_update(),
            Action::RegisterProtocol => match std::env::current_exe() {
                Ok(exe) => {
                    self.pending.push(External::RegisterProtocol(exe.clone()));
                    self.set_status(
                        "Protocol",
                        format!("Registering ojbs:// for {}…", exe.display()),
                        Tone::Info,
                    );
                }
                Err(e) => self.set_error(format!("Could not locate the launcher executable: {e}")),
            },
            Action::DismissDeepLink => self.deeplink_notice = None,
            // -- settings breadth -------------------------------------------
            Action::MemoryPreset(mb) => self.set_memory_preset(mb),
            Action::MemoryDetect => self.detect_memory(),
            Action::ResolutionPreset(w, h) => self.set_resolution_preset(w, h),
            Action::LowLatencyToggle(field) => self.toggle_low_latency(field),
            Action::LowLatencyFpsDown => self.step_fps_cap(-(FPS_STEP as i32)),
            Action::LowLatencyFpsUp => self.step_fps_cap(FPS_STEP as i32),
            Action::LowLatencyPreRenderDown => self.step_pre_render(-1),
            Action::LowLatencyPreRenderUp => self.step_pre_render(1),
            Action::JvmTuningToggle(field) => self.toggle_jvm_tuning(field),
            Action::JvmPauseDown => self.step_jvm_pause(-(JVM_PAUSE_STEP as i32)),
            Action::JvmPauseUp => self.step_jvm_pause(JVM_PAUSE_STEP as i32),
            Action::JvmCollectorCycle => self.cycle_jvm_collector(),
            // -- OptiFine --
            Action::OptiFineToggle(field) => self.toggle_optifine(field),
            Action::OptifineToggle(field) => self.toggle_optifine(field),
            Action::OptiFineAaDown | Action::OptiFineAaLevelDown => self.step_optifine_aa(-(1 as i32)),
            Action::OptiFineAaUp | Action::OptiFineAaLevelUp => self.step_optifine_aa(1),
            Action::OptiFineChunkUpdatesDown | Action::OptiFineChunkUpdateDown => self.step_optifine_chunk_updates(-1),
            Action::OptiFineChunkUpdatesUp | Action::OptiFineChunkUpdateUp => self.step_optifine_chunk_updates(1),
            Action::OptiFineMipmapsDown | Action::OptiFineMipmapDown | Action::OptiFineMipmapLevelsDown => self.step_optifine_mipmaps(-1),
            Action::OptiFineMipmapsUp | Action::OptiFineMipmapUp | Action::OptiFineMipmapLevelsUp => self.step_optifine_mipmaps(1),
            Action::OptiFineReset
            | Action::ResetOptiFine
            | Action::ResetOptiFineToLunar
            | Action::ResetOptiFineToLunarDefaults
            | Action::ResetOptiFineDefaults
            | Action::ResetOptiFineFromLunar => self.reset_optifine_to_lunar(),
            Action::ToggleAfterLaunch => self.cycle_after_launch(),
            Action::ToggleHideToTray => {
                self.config.hide_to_tray = !self.config.hide_to_tray;
                let on = self.config.hide_to_tray;
                self.persist(&format!("Hide to tray {}.", if on { "on" } else { "off" }));
            }
            Action::ToggleAutoUpdate => {
                self.config.auto_update = !self.config.auto_update;
                let on = self.config.auto_update;
                self.persist(&format!("Auto update {}.", if on { "on" } else { "off" }));
            }
            Action::ToggleMirrorToLunar => {
                self.config.mirror_to_lunar = !self.config.mirror_to_lunar;
                let on = self.config.mirror_to_lunar;
                self.persist(&format!("Mirror to Lunar {}.", if on { "on" } else { "off" }));
            }
            Action::ToggleJavaAutoDownload => {
                self.config.java.auto_download = !self.config.java.auto_download;
                let on = self.config.java.auto_download;
                self.persist(&format!("Java auto-download {}.", if on { "on" } else { "off" }));
            }
            Action::CycleAssetsMode => self.cycle_assets_mode(),
            Action::OpenJavaStore => self.open_java_store(),
            Action::ClearSettingsSearch => {
                self.settings_search.clear();
                self.settings_scroll = 0;
                if self.focus == Some(Field::SettingsSearch) {
                    self.focus = None;
                }
            }
            // -- logs --------------------------------------------------------
            Action::ToggleLogRegex => {
                self.config.log_regex = !self.config.log_regex;
                let on = self.config.log_regex;
                self.persist_config_quiet();
                self.set_status(
                    "Logs",
                    format!("Regex search {}.", if on { "on" } else { "off (substring)" }),
                    Tone::Info,
                );
            }
            Action::ClearLogSearch => {
                self.config.log_search.clear();
                self.persist_config_quiet();
            }
            Action::CopyLogs => self.do_copy_logs(),
            Action::RelaunchLaunch => self.do_relaunch(),
            // -- per-profile launch overrides --------------------------------
            Action::ToggleProfileOptionsEditor => self.toggle_profile_options_editor(),
            Action::ProfileMemoryDown => self.step_profile_memory(-(MEMORY_STEP_MB as i32)),
            Action::ProfileMemoryUp => self.step_profile_memory(MEMORY_STEP_MB as i32),
            Action::ProfileWidthDown => self.step_profile_width(-(GAME_RES_STEP as i32)),
            Action::ProfileWidthUp => self.step_profile_width(GAME_RES_STEP as i32),
            Action::ProfileHeightDown => self.step_profile_height(-(GAME_RES_STEP as i32)),
            Action::ProfileHeightUp => self.step_profile_height(GAME_RES_STEP as i32),
            Action::ToggleProfileFullscreen => self.toggle_profile_fullscreen(),
            // -- shell chrome -------------------------------------------------
            Action::Window(control) => {
                self.inbox_open = false;
                self.pending.push(External::Window(control));
            }
            Action::ToggleInbox => {
                self.inbox_open = !self.inbox_open;
                self.version_menu_open = false;
                self.profile_menu_open = false;
            }
            Action::RailUnavailable(entry) => self.set_status(
                "Launcher",
                format!("{} isn't available in this build yet.", entry.label()),
                Tone::Info,
            ),
            Action::CarouselPrev | Action::CarouselNext => {
                let visible = self.carousel_visible.max(1);
                let delta = if matches!(action, Action::CarouselPrev) { -1 } else { 1 };
                self.home_carousel = carousel_step(
                    self.home_carousel,
                    self.servers.len(),
                    visible,
                    delta,
                );
            }
            Action::QuickPlayTile(index) => {
                self.do_select_server(index);
                self.screen = Screen::Servers;
                self.hover = None;
                self.pressed = None;
                self.version_menu_open = false;
                self.profile_menu_open = false;
            }
        }
    }

    fn do_switch_account(&mut self, index: usize) {
        let Some(summary) = self.accounts.get(index).cloned() else {
            return;
        };
        let display_name = summary.display_name().to_string();
        let key = summary.key.clone();
        let result = match self.account_manager.as_mut() {
            Some(manager) => manager.switch(&key).map_err(|e| e.to_string()),
            None => Err("No account store is open.".to_string()),
        };
        let outcome = match result {
            Ok(outcome) => outcome,
            Err(error) => {
                self.account_notice(
                    Tone::Error,
                    format!("Could not switch active account: {error}"),
                );
                return;
            }
        };
        self.config.account.mode = "lunar".to_string();
        self.config.account.query.clear();
        let config_saved = self.persist_config();
        let accounts_saved = self.save_accounts();

        let mut message = format!("Active account set to {display_name}");
        if outcome.lunar_local_id.is_some() {
            message.push_str(" (Lunar accounts.json mirrored)");
        }
        message.push('.');
        let mut tone = if config_saved.is_ok() { Tone::Ok } else { Tone::Warn };
        if let Err(e) = &accounts_saved {
            tone = Tone::Error;
            message.push_str(&format!(" Account store not saved: {e}"));
        }
        if let Err(e) = &config_saved {
            message.push_str(&format!(" launcher.json not saved: {e}"));
        }
        let pids = ojbs_accounts::lunar::running_pids(&self.paths.lunar_dir);
        self.accounts_restart_note = if pids.is_empty() {
            None
        } else {
            let pids: Vec<String> = pids.iter().map(u32::to_string).collect();
            Some(format!(
                "Lunar Client is running (pid {}). Restart Lunar for the new active account to take effect.",
                pids.join(", ")
            ))
        };
        self.account_notice(tone, message);
    }

    fn do_remove_account(&mut self, index: usize) {
        let Some(summary) = self.accounts.get(index).cloned() else {
            return;
        };
        let name = summary.display_name().to_string();
        let key = summary.key.clone();
        self.run_account_operation(
            move |manager| manager.remove(&key).map_err(|e| e.to_string()),
            move |removed| {
                let mut stores = Vec::new();
                if removed.store.is_some() {
                    stores.push("ojbs");
                }
                if removed.lunar.is_some() {
                    stores.push("Lunar");
                }
                if removed.metadata_removed {
                    stores.push("metadata");
                }
                let where_text = if stores.is_empty() {
                    "nowhere".to_string()
                } else {
                    stores.join(" + ")
                };
                (Tone::Info, format!("Removed {name} from {where_text}."))
            },
        );
        // A removed account can no longer be the configured query.
        self.config.account.query.clear();
    }

    fn do_import_lunar_accounts(&mut self) {
        let lunar_root = self.paths.lunar_dir.clone();
        self.run_account_operation(
            move |manager| manager.import_lunar(&lunar_root).map_err(|e| e.to_string()),
            |report| {
                let tone = if report.imported + report.updated == 0 {
                    Tone::Warn
                } else {
                    Tone::Ok
                };
                (
                    tone,
                    format!(
                        "Lunar import: {} new, {} updated, {} skipped{}.",
                        report.imported,
                        report.updated,
                        report.skipped,
                        warning_suffix(&report.warnings)
                    ),
                )
            },
        );
    }

    fn do_add_from_alt_manager(&mut self) {
        let path = lunar_alt_store::altmanager_path(&self.mc_root);
        let alts = if path.exists() {
            match AltStore::load(&path) {
                Ok(alts) => alts,
                Err(error) => {
                    self.account_notice(
                        Tone::Error,
                        format!("Alt manager {}: {error}", path.display()),
                    );
                    return;
                }
            }
        } else {
            match AltStore::from_json(path.clone(), "[]") {
                Ok(alts) => alts,
                Err(error) => {
                    self.account_notice(
                        Tone::Error,
                        format!("Alt manager {}: {error}", path.display()),
                    );
                    return;
                }
            }
        };
        let source = path.display().to_string();
        self.run_account_operation(
            move |manager| manager.import_altmanager(&alts).map_err(|e| e.to_string()),
            move |report| {
                let tone = if report.imported + report.updated == 0 {
                    Tone::Warn
                } else {
                    Tone::Ok
                };
                (
                    tone,
                    format!(
                        "Alt manager import from {source}: {} new, {} updated, {} skipped{}.",
                        report.imported,
                        report.updated,
                        report.skipped,
                        warning_suffix(&report.warnings)
                    ),
                )
            },
        );
    }

    fn do_export_accounts_json(&mut self) {
        let Some(manager) = self.account_manager.as_ref() else {
            self.account_notice(Tone::Error, "No account store is open.".to_string());
            return;
        };
        let text = match manager.export_json() {
            Ok(text) => text,
            Err(error) => {
                self.account_notice(Tone::Error, format!("Export failed: {error}"));
                return;
            }
        };
        let path = self.accounts_export_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&path, text) {
            Ok(()) => self.account_notice(
                Tone::Ok,
                format!(
                    "Exported {} account(s) to {} (contains credentials).",
                    self.accounts.len(),
                    path.display()
                ),
            ),
            Err(error) => self.account_notice(
                Tone::Error,
                format!("Could not write {}: {error}", path.display()),
            ),
        }
    }

    fn do_import_accounts_json(&mut self) {
        let path = self.accounts_export_path();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                self.account_notice(
                    Tone::Error,
                    format!("Could not read {}: {error}", path.display()),
                );
                return;
            }
        };
        self.run_account_operation(
            move |manager| manager.import_json(&text).map_err(|e| e.to_string()),
            |report| {
                (
                    Tone::Ok,
                    format!(
                        "JSON import: {} new, {} updated, {} metadata merged, {} skipped{}.",
                        report.imported,
                        report.updated,
                        report.metadata_merged,
                        report.skipped,
                        if report.active_selected { ", active restored" } else { "" }
                    ),
                )
            },
        );
    }

    fn do_refresh_account(&mut self, index: usize) {
        let Some(summary) = self.accounts.get(index).cloned() else {
            return;
        };
        if self.refreshing.is_some() {
            let msg = "A token refresh is already running — wait for it to finish.".to_string();
            self.account_notice(Tone::Warn, msg);
            return;
        }
        let Some(local_id) = summary.lunar_local_id.clone() else {
            let msg = format!(
                "{} has no Lunar entry; the refresh worker only reaches Lunar-backed tokens.",
                summary.display_name()
            );
            self.account_notice(Tone::Warn, msg);
            return;
        };
        if !summary.refreshable {
            let msg = format!(
                "{} has no refresh token stored; sign in with Lunar Client to renew it.",
                summary.display_name()
            );
            self.account_notice(Tone::Error, msg);
            return;
        }
        self.refresh_queue.clear();
        self.refreshing = Some(local_id.clone());
        self.refresh_lines.clear();
        let msg = format!("Refreshing token for {}…", summary.display_name());
        self.account_notice(Tone::Info, msg);
        self.pending.push(External::StartRefresh {
            accounts_path: self.accounts_path(),
            local_id,
        });
    }

    fn do_refresh_due(&mut self) {
        if self.refreshing.is_some() {
            self.account_notice(
                Tone::Warn,
                "A token refresh is already running — wait for it to finish.".to_string(),
            );
            return;
        }
        let now = worker::unix_secs_now();
        let due = self
            .account_manager
            .as_ref()
            .map(|manager| manager.refresh_due(now, DEFAULT_REFRESH_MARGIN_SECS))
            .unwrap_or_default();
        if due.is_empty() {
            self.account_notice(
                Tone::Info,
                format!("Refresh due: nothing is due (next: {}).", self.refresh_deadline_text(now)),
            );
            return;
        }
        self.refresh_queue.clear();
        for candidate in &due {
            if let Some(local_id) = &candidate.lunar_local_id {
                self.refresh_queue
                    .push_back((local_id.clone(), candidate.name.clone()));
            }
        }
        let queued = self.refresh_queue.len();
        if queued == 0 {
            self.account_notice(
                Tone::Warn,
                format!(
                    "{} account(s) due, but none has a Lunar-backed token the refresh worker can reach.",
                    due.len()
                ),
            );
            return;
        }
        self.account_notice(
            Tone::Info,
            format!("Refresh due: {queued} of {} due account(s) queued.", due.len()),
        );
        self.start_next_refresh();
    }

    /// Start the next queued refresh, if any (called by Refresh due and on Done).
    fn start_next_refresh(&mut self) {
        if self.refreshing.is_some() {
            return;
        }
        let Some((local_id, name)) = self.refresh_queue.pop_front() else {
            return;
        };
        self.refreshing = Some(local_id.clone());
        self.refresh_lines.clear();
        self.account_notice(Tone::Info, format!("Refreshing token for {name}…"));
        self.pending.push(External::StartRefresh {
            accounts_path: self.accounts_path(),
            local_id,
        });
    }

    /// Mirror a just-refreshed Lunar account into the ojbs store and save every
    /// store through the manager (the worker already wrote Lunar's file).
    fn persist_refreshed_account(&mut self, local_id: &str) {
        let Some(manager) = self.account_manager.as_mut() else {
            return;
        };
        let Some(account) = manager.lunar().and_then(|lunar| {
            lunar
                .accounts()
                .into_iter()
                .find(|account| account.local_id == local_id)
        }) else {
            return;
        };
        let merged = manager.add_lunar_account(&account);
        let saved = manager.save();
        if merged.is_ok() && saved.is_ok() {
            self.reload_accounts();
        } else {
            let error = merged
                .err()
                .map(|e| e.to_string())
                .or_else(|| saved.err().map(|e| e.to_string()))
                .unwrap_or_default();
            self.push_refresh_line(format!("accounts: refreshed tokens not mirrored: {error}"));
        }
    }

    fn do_add_microsoft_account(&mut self) {
        if self.sign_in.is_some() {
            let msg = "A Microsoft sign-in is already running — finish it or press Cancel."
                .to_string();
            self.accounts_notice = Some((Tone::Warn, msg.clone()));
            self.set_status("Accounts", msg, Tone::Warn);
            return;
        }
        self.sign_in_rows.clear();
        self.push_sign_in_line("Opening Microsoft sign-in…".to_string());
        let msg = "Requesting a Microsoft sign-in code…".to_string();
        self.accounts_notice = Some((Tone::Info, msg.clone()));
        self.set_status("Accounts", msg, Tone::Info);
        self.pending.push(External::StartSignIn {
            accounts_path: self.accounts_path(),
            lunar_dir: self.paths.lunar_dir.clone(),
        });
    }

    fn do_cancel_sign_in(&mut self) {
        let Some(handle) = &self.sign_in else {
            return;
        };
        handle.cancel();
        let msg = "Cancelling Microsoft sign-in…".to_string();
        self.accounts_notice = Some((Tone::Info, msg.clone()));
        self.set_status("Accounts", msg, Tone::Info);
    }

    fn do_use_offline(&mut self) {
        match crate::accounts_flow::validate_offline_name(&self.offline_input) {
            Ok(name) => {
                self.config.account.mode = "offline".to_string();
                self.config.account.offline_name = name.clone();
                self.config.account.query.clear();
                self.offline_input = name.clone();
                let msg = format!("Offline mode active — player name {name}. Lunar accounts untouched.");
                match self.persist_config() {
                    Ok(()) => {
                        self.accounts_notice = Some((Tone::Ok, msg.clone()));
                        self.set_status("Accounts", msg, Tone::Ok);
                    }
                    Err(e) => {
                        self.accounts_notice = Some((Tone::Error, e.clone()));
                        self.set_error(e);
                    }
                }
                self.focus = None;
            }
            Err(e) => {
                self.accounts_notice = Some((Tone::Error, e.clone()));
                self.set_status("Accounts", e, Tone::Error);
            }
        }
    }

    fn do_use_profile(&mut self, index: usize) {
        let Some(summary) = self.profiles.get(index).cloned() else {
            return;
        };
        let name = summary.entry.name.clone();
        self.config.profile_name = name.clone();
        match self.persist_config() {
            Ok(()) => self.set_status(
                "Profiles",
                format!(
                    "Launcher profile set to \"{name}\" (stored in launcher.json; Lunar files untouched)."
                ),
                Tone::Ok,
            ),
            Err(e) => self.set_error(e),
        }
    }

    fn do_open_profile_folder(&mut self, index: usize) {
        let Some(summary) = self.profiles.get(index).cloned() else {
            return;
        };
        if summary.folder.is_dir() {
            let folder = summary.folder.clone();
            self.pending.push(External::OpenPath(folder.clone()));
            self.set_status(
                "Profiles",
                format!("Opened profile folder: {}", folder.display()),
                Tone::Info,
            );
        } else {
            self.set_status(
                "Profiles",
                format!("Profile folder not found at {}.", summary.folder.display()),
                Tone::Error,
            );
        }
    }

    fn profile_ok(&mut self, message: String) {
        self.profiles_notice = Some((Tone::Ok, message.clone()));
        self.set_status("Profiles", message, Tone::Ok);
    }

    fn profile_err(&mut self, message: String) {
        self.profiles_notice = Some((Tone::Error, message.clone()));
        self.set_status("Profiles", message, Tone::Error);
    }

    fn profile_store_unavailable(&mut self) {
        self.profile_err(format!(
            "No writable profile store at {}.",
            profiles::profile_manager_path(&self.paths.lunar_dir).display()
        ));
    }

    fn do_create_profile(&mut self) {
        let Some(store) = self.profile_store.as_ref() else {
            self.profile_store_unavailable();
            return;
        };
        let name = next_profile_name(store);
        let clone_from = self.selected_profile;
        let store = self.profile_store.as_mut().unwrap();
        match store.create(&name, clone_from) {
            Ok(index) => {
                self.reload_profiles();
                if index < self.profiles.len() {
                    self.selected_profile = Some(index);
                }
                self.profile_ok(format!("Created profile \"{name}\"."));
            }
            Err(error) => self.profile_err(error),
        }
    }

    fn do_duplicate_profile(&mut self, index: usize) {
        if self.profile_store.is_none() {
            self.profile_store_unavailable();
            return;
        }
        let result = self.profile_store.as_mut().unwrap().duplicate(index);
        match result {
            Ok(new_index) => {
                self.reload_profiles();
                if new_index < self.profiles.len() {
                    self.selected_profile = Some(new_index);
                }
                self.profile_ok(format!("Duplicated profile {} as #{}.", index + 1, new_index + 1));
            }
            Err(error) => self.profile_err(error),
        }
    }

    /// First click starts the inline rename, a second click (or Enter) commits it.
    fn do_rename_profile(&mut self, index: usize) {
        if self.renaming_profile == Some(index) {
            self.commit_profile_rename();
            return;
        }
        let Some(store) = self.profile_store.as_ref() else {
            self.profile_store_unavailable();
            return;
        };
        if store.is_protected(index) {
            self.profile_err(format!(
                "The built-in {} profile cannot be renamed.",
                profiles::DEFAULT_PROFILE_NAME
            ));
            return;
        }
        let Some(summary) = self.profiles.get(index) else {
            return;
        };
        self.profile_name_input = summary.entry.display_name.clone();
        self.renaming_profile = Some(index);
        self.selected_profile = Some(index);
        self.focus = Some(Field::ProfileName);
        self.set_status(
            "Profiles",
            format!(
                "Renaming \"{}\" — Enter to save, Esc to cancel.",
                summary.entry.display_name
            ),
            Tone::Info,
        );
    }

    fn commit_profile_rename(&mut self) {
        let Some(index) = self.renaming_profile else {
            return;
        };
        if self.profile_store.is_none() {
            self.profile_store_unavailable();
            return;
        }
        let old_name = self.profiles.get(index).map(|p| p.entry.name.clone());
        let name = self.profile_name_input.clone();
        let result = self.profile_store.as_mut().unwrap().rename(index, &name);
        match result {
            Ok(()) => {
                self.renaming_profile = None;
                self.focus = None;
                self.reload_profiles();
                let actual = self
                    .profiles
                    .get(index)
                    .map(|p| p.entry.name.clone())
                    .unwrap_or(name);
                if let Some(old) = old_name.filter(|old| *old != actual) {
                    let mut config_changed = false;
                    if self.config.profile_name.trim() == old {
                        self.config.profile_name = actual.clone();
                        config_changed = true;
                    }
                    if let Some(options) = self.config.profile_overrides.remove(&old) {
                        self.config.profile_overrides.insert(actual.clone(), options);
                        config_changed = true;
                    }
                    if config_changed {
                        let _ = self.config.save(&self.paths.own);
                    }
                }
                self.profile_ok(format!("Renamed profile to \"{actual}\"."));
            }
            Err(error) => self.profile_err(error),
        }
    }

    fn do_delete_profile(&mut self, index: usize) {
        let Some(name) = self.profiles.get(index).map(|p| p.entry.name.clone()) else {
            return;
        };
        if self.profile_store.is_none() {
            self.profile_store_unavailable();
            return;
        }
        let result = self.profile_store.as_mut().unwrap().delete(index);
        match result {
            Ok(backup) => {
                self.selected_profile = None;
                self.reload_profiles();
                let mut config_changed = self.config.profile_overrides.remove(&name).is_some();
                if self.config.profile_name.trim() == name {
                    let next = self
                        .profiles
                        .iter()
                        .find(|p| p.entry.active)
                        .or_else(|| self.profiles.iter().find(|p| p.entry.default))
                        .or_else(|| self.profiles.first())
                        .map(|p| p.entry.name.clone());
                    if let Some(next) = next {
                        self.config.profile_name = next;
                        config_changed = true;
                    }
                }
                if config_changed {
                    let _ = self.config.save(&self.paths.own);
                }
                let message = match backup {
                    Some(path) => format!(
                        "Deleted \"{name}\"; its folder is kept at {}.",
                        path.display()
                    ),
                    None => format!("Deleted \"{name}\"."),
                };
                self.profile_ok(message);
            }
            Err(error) => self.profile_err(error),
        }
    }

    fn do_set_profile_icon(&mut self, index: usize, icon: &str, server: &str) {
        if self.profile_store.is_none() {
            self.profile_store_unavailable();
            return;
        }
        let result = self.profile_store.as_mut().unwrap().set_meta(index, icon, server);
        match result {
            Ok(()) => {
                self.reload_profiles();
                self.profile_ok(format!(
                    "Profile icon set to \"{}\".",
                    if icon.is_empty() { "(none)" } else { icon }
                ));
            }
            Err(error) => self.profile_err(error),
        }
    }

    fn do_edit_profile_setting(
        &mut self,
        index: usize,
        file: &str,
        key: &str,
        value: serde_json::Value,
    ) {
        if key.trim().is_empty() {
            self.profile_err("Setting key is required.".to_string());
            return;
        }
        if self.profile_store.is_none() {
            self.profile_store_unavailable();
            return;
        }
        let result = self
            .profile_store
            .as_ref()
            .unwrap()
            .set_setting(index, file, key, value.clone());
        match result {
            Ok(()) => {
                self.reload_profiles();
                self.profile_ok(format!("Set {file} · {key} = {value}."));
            }
            Err(error) => self.profile_err(error),
        }
    }

    /// Open (or refresh) the Import from Lunar panel for [`App::lunar_import_source`].
    fn do_preview_lunar_import(&mut self) {
        let raw = self.lunar_import_source.trim().to_string();
        if self.profile_store.is_none() {
            self.profile_store_unavailable();
            return;
        }
        let preview = if raw.is_empty() {
            LunarImportPreview {
                error: Some("Enter the Lunar folder to import from first.".to_string()),
                ..Default::default()
            }
        } else {
            self.profile_store
                .as_ref()
                .unwrap()
                .preview_lunar_import(Path::new(&raw))
        };
        self.lunar_import_source_used = if raw.is_empty() { None } else { Some(PathBuf::from(raw)) };
        self.lunar_import_outcome = None;
        let tone = if preview.error.is_some() { Tone::Warn } else { Tone::Info };
        let summary = preview.summary();
        self.lunar_import_preview = Some(preview);
        self.set_status("Profiles", summary, tone);
    }

    /// Run the previewed import; the panel closes and the profile list reloads.
    fn do_confirm_lunar_import(&mut self) {
        let Some(source) = self.lunar_import_source_used.clone() else {
            self.set_status("Profiles", "Preview the Lunar import first.", Tone::Warn);
            return;
        };
        if self.profile_store.is_none() {
            self.profile_store_unavailable();
            return;
        }
        let result = self.profile_store.as_mut().unwrap().import_from_lunar(&source);
        match result {
            Ok(outcome) => {
                let message = lunar_import_outcome_text(&outcome);
                let tone = if outcome.failures.is_empty() { Tone::Ok } else { Tone::Warn };
                self.lunar_import_outcome = Some(outcome);
                self.lunar_import_preview = None;
                self.lunar_import_source_used = None;
                if self.focus == Some(Field::LunarImportSource) {
                    self.focus = None;
                }
                self.reload_profiles();
                self.profiles_notice = Some((tone, message.clone()));
                self.set_status("Profiles", message, tone);
            }
            Err(error) => self.profile_err(format!("Lunar import failed: {error}")),
        }
    }

    /// Close the Import from Lunar panel without writing anything.
    fn do_cancel_lunar_import(&mut self) {
        let was_open = self.lunar_import_preview.take().is_some();
        self.lunar_import_source_used = None;
        if self.focus == Some(Field::LunarImportSource) {
            self.focus = None;
        }
        if was_open {
            self.set_status("Profiles", "Lunar profile import cancelled.", Tone::Info);
        }
    }

    fn do_select_server(&mut self, index: usize) {
        let Some(entry) = self.servers.get(index).cloned() else {
            return;
        };
        self.selected_server = Some(index);
        self.server_form = ServerForm::from_entry(&entry);
        self.focus = None;
    }

    fn do_save_server(&mut self) {
        let form = self.server_form.clone();
        let entry = match servers::form_to_entry(&form.name, &form.address, &form.port, &form.note) {
            Ok(entry) => entry,
            Err(e) => {
                self.set_status("Servers", e, Tone::Error);
                return;
            }
        };
        let previous = self
            .selected_server
            .and_then(|index| self.servers.get(index))
            .cloned();
        let index = servers::upsert_server(&mut self.servers, self.selected_server, entry);
        let path = self.servers_path();
        match servers::save_servers(&path, &self.servers) {
            Ok(()) => {
                self.servers_error = None;
                self.selected_server = Some(index);
                let saved = self.servers[index].clone();
                // A saved address/port may point somewhere else now: never show a stale ping.
                if let Some(previous) = previous {
                    self.ping_cache.invalidate(&previous);
                }
                self.ping_cache.invalidate(&saved);
                self.servers_notice = None;
                self.server_form = ServerForm::from_entry(&saved);
                self.focus = None;
                self.set_status(
                    "Servers",
                    format!(
                        "Saved \"{}\" ({}) to {}.",
                        saved.name,
                        saved.address_label(),
                        path.display()
                    ),
                    Tone::Ok,
                );
            }
            Err(e) => {
                // Roll the in-memory list back so the UI matches disk again.
                self.load_servers_initial();
                self.set_status(
                    "Servers",
                    format!("Could not save {}: {e}", path.display()),
                    Tone::Error,
                );
            }
        }
    }

    fn do_remove_server(&mut self) {
        let Some(index) = self.selected_server else {
            return;
        };
        if index >= self.servers.len() {
            self.selected_server = None;
            return;
        }
        let removed = self.servers.remove(index);
        let path = self.servers_path();
        match servers::save_servers(&path, &self.servers) {
            Ok(()) => {
                self.servers_error = None;
                self.ping_cache.invalidate(&removed);
                self.servers_notice = None;
                self.selected_server = None;
                self.server_form = ServerForm::default();
                self.focus = None;
                self.set_status(
                    "Servers",
                    format!("Removed \"{}\" from {}.", removed.name, path.display()),
                    Tone::Info,
                );
            }
            Err(e) => {
                self.load_servers_initial();
                self.set_status(
                    "Servers",
                    format!("Could not save {}: {e}", path.display()),
                    Tone::Error,
                );
            }
        }
    }

    fn do_join_server(&mut self, index: usize) {
        let Some(entry) = self.servers.get(index).cloned() else {
            return;
        };
        if !self.can_play() {
            return;
        }
        if self.drawer_open {
            self.close_drawer();
        }
        self.start_launch_job(servers::quickplay_args(&entry));
    }

    fn step_memory(&mut self, delta: i32) {
        let current = self.global_memory_mb();
        let next = step_memory(current, delta);
        if next == current && self.config.memory_mb.is_some() {
            return;
        }
        self.config.memory_mb = Some(next);
        self.persist(&format!("Memory set to {next} MB."));
    }

    /// Heap from the global setting and Lunar only (ignores a profile override so the
    /// Settings stepper always moves the value it edits).
    fn global_memory_mb(&self) -> u32 {
        launch_options::resolve_memory(
            self.config.memory_mb,
            None,
            self.lunar_defaults.allocated_memory_mb,
        )
    }

    /// One width-stepper click; an unset width starts from the game's 1280 default.
    fn step_resolution_width(&mut self, delta: i32) {
        let current = if self.config.resolution.width == 0 {
            1280
        } else {
            self.config.resolution.width
        };
        let next = step_clamped(current, delta, GAME_WIDTH_MIN, GAME_WIDTH_MAX, GAME_RES_STEP);
        if next == self.config.resolution.width {
            return;
        }
        self.config.resolution.width = next;
        self.persist(&format!("Game width set to {next}."));
    }

    /// One height-stepper click; an unset height starts from the game's 720 default.
    fn step_resolution_height(&mut self, delta: i32) {
        let current = if self.config.resolution.height == 0 {
            720
        } else {
            self.config.resolution.height
        };
        let next = step_clamped(current, delta, GAME_HEIGHT_MIN, GAME_HEIGHT_MAX, GAME_RES_STEP);
        if next == self.config.resolution.height {
            return;
        }
        self.config.resolution.height = next;
        self.persist(&format!("Game height set to {next}."));
    }

    // -- Settings actions ----------------------------------------------------

    fn set_memory_preset(&mut self, mb: u32) {
        let next = launch_options::clamped_memory(mb);
        self.config.memory_mb = Some(next);
        self.persist(&format!("Memory set to {next} MB."));
    }

    /// Half of physical RAM, clamped into the stepper range (OneLauncher's recommendation).
    fn detect_memory(&mut self) {
        match launch_options::physical_memory_mb() {
            Some(phys) => {
                let half = (phys / 2).clamp(MEMORY_MIN_MB, MEMORY_MAX_MB);
                let next = step_clamped(half, 0, MEMORY_MIN_MB, MEMORY_MAX_MB, MEMORY_STEP_MB);
                self.config.memory_mb = Some(next);
                self.persist(&format!(
                    "Detected {phys} MB physical; heap set to {next} MB (half, capped at {MEMORY_MAX_MB})."
                ));
            }
            None => self.set_status("Settings", "Could not query physical memory.", Tone::Warn),
        }
    }

    fn set_resolution_preset(&mut self, width: u32, height: u32) {
        self.config.resolution.width = width.clamp(GAME_WIDTH_MIN, GAME_WIDTH_MAX);
        self.config.resolution.height = height.clamp(GAME_HEIGHT_MIN, GAME_HEIGHT_MAX);
        self.persist(&format!(
            "Game resolution set to {}×{}.",
            self.config.resolution.width, self.config.resolution.height
        ));
    }

    fn toggle_low_latency(&mut self, field: LowLatencyField) {
        let next = !field.get(&self.config.low_latency);
        field.set(&mut self.config.low_latency, next);
        self.config.low_latency.sanitize();
        self.persist(&format!("{} {}.", field.label(), if next { "on" } else { "off" }));
    }

    fn toggle_jvm_tuning(&mut self, field: JvmTuningField) {
        let next = !field.get(&self.config.jvm_tuning);
        field.set(&mut self.config.jvm_tuning, next);
        self.config.jvm_tuning.sanitize();
        self.persist(&format!("{} {}.", field.label(), if next { "on" } else { "off" }));
    }

    fn step_jvm_pause(&mut self, delta: i32) {
        let current = self
            .config
            .jvm_tuning
            .max_gc_pause_millis
            .unwrap_or(crate::launch::GC_PAUSE_DEFAULT_MS);
        let next = (current as i64 + delta as i64).clamp(
            crate::launch::GC_PAUSE_MIN_MS as i64,
            crate::launch::GC_PAUSE_MAX_MS as i64,
        ) as u32;
        if self.config.jvm_tuning.max_gc_pause_millis == Some(next) {
            return;
        }
        self.config.jvm_tuning.max_gc_pause_millis = Some(next);
        self.persist(&format!("GC pause target {next} ms."));
    }

    fn cycle_jvm_collector(&mut self) {
        let zgc = self
            .config
            .jvm_tuning
            .collector
            .trim()
            .eq_ignore_ascii_case(COLLECTOR_ZGC);
        let next = if zgc { COLLECTOR_G1 } else { COLLECTOR_ZGC };
        self.config.jvm_tuning.collector = next.to_string();
        self.config.jvm_tuning.sanitize();
        self.persist(&format!(
            "GC collector {}.",
            if zgc { "G1" } else { "ZGC" }
        ));
    }

    fn toggle_optifine(&mut self, field: OptiFineField) {
        let next = !field.get(&self.config.optifine);
        field.set(&mut self.config.optifine, next);
        self.config.optifine.sanitize();
        self.persist(&format!("{} {}.", field.label(), if next { "on" } else { "off" }));
    }

    fn step_optifine_aa(&mut self, delta: i32) {
        let current = self.config.optifine.aa_level as i64;
        let next = (current + delta as i64).clamp(0, OPTIFINE_AA_LEVEL_MAX as i64) as u32;
        if self.config.optifine.aa_level == next {
            return;
        }
        self.config.optifine.aa_level = next;
        self.config.optifine.sanitize();
        self.persist(&format!("AA level {next}."));
    }

    fn step_optifine_chunk_updates(&mut self, delta: i32) {
        let current = self.config.optifine.chunk_updates as i64;
        let next = (current + delta as i64).clamp(
            OPTIFINE_CHUNK_UPDATES_MIN as i64,
            OPTIFINE_CHUNK_UPDATES_MAX as i64,
        ) as u32;
        if self.config.optifine.chunk_updates == next {
            return;
        }
        self.config.optifine.chunk_updates = next;
        self.config.optifine.sanitize();
        self.persist(&format!("Chunk updates {next}."));
    }

    fn step_optifine_mipmaps(&mut self, delta: i32) {
        let current = self.config.optifine.mipmap_levels as i64;
        let next = (current + delta as i64).clamp(0, OPTIFINE_MIPMAP_LEVELS_MAX as i64) as u32;
        if self.config.optifine.mipmap_levels == next {
            return;
        }
        self.config.optifine.mipmap_levels = next;
        self.config.optifine.sanitize();
        self.persist(&format!("Mipmaps {next}."));
    }

    fn reset_optifine_to_lunar(&mut self) {
        self.config.optifine = OptiFineConfig::default();
        self.config.optifine.sanitize();
        self.persist("OptiFine reset to Lunar defaults.");
    }

    fn step_fps_cap(&mut self, delta: i32) {
        let current = self.config.low_latency.fps_cap;
        let next = if current == 0 && delta > 0 {
            FPS_AUTO_START
        } else {
            (current as i64 + delta as i64).clamp(0, crate::launch::FPS_CAP_MAX as i64) as u32
        };
        if next == current {
            return;
        }
        self.config.low_latency.fps_cap = next;
        self.persist(&format!(
            "FPS cap {}.",
            if next == 0 { "automatic".to_string() } else { format!("{next}") }
        ));
    }

    fn step_pre_render(&mut self, delta: i32) {
        let current = self.config.low_latency.pre_rendered_frames;
        let next = (current as i32 + delta).clamp(1, 8) as u32;
        if next == current {
            return;
        }
        self.config.low_latency.pre_rendered_frames = next;
        self.persist(&format!("Pre-rendered frames set to {next}."));
    }

    fn cycle_after_launch(&mut self) {
        let next = match AfterLaunch::from_config(&self.config.after_launch) {
            AfterLaunch::Hide => "minimize",
            AfterLaunch::Minimize => "keep",
            AfterLaunch::Keep => "hide",
        };
        self.config.after_launch = next.to_string();
        self.persist(&format!("After launch set to {next}."));
    }

    fn cycle_assets_mode(&mut self) {
        let mode = self.config.assets_mode.trim().to_ascii_lowercase();
        let next = if mode.is_empty() || mode == "default" {
            "lunar"
        } else {
            "default"
        };
        self.config.assets_mode = next.to_string();
        self.persist(&format!("Assets mode set to {next}."));
    }

    fn open_java_store(&mut self) {
        let dir = PathBuf::from(self.config.effective_game_dir())
            .join("runtime")
            .join(crate::jre::LEGACY_COMPONENT);
        if dir.is_dir() {
            self.pending.push(External::OpenPath(dir.clone()));
            self.set_status(
                "Settings",
                format!("Opened Java runtime store: {}", dir.display()),
                Tone::Info,
            );
        } else {
            self.set_status(
                "Settings",
                format!(
                    "Java runtime store not installed yet at {} (Play installs it when auto-download is on).",
                    dir.display()
                ),
                Tone::Info,
            );
        }
    }

    fn do_copy_logs(&mut self) {
        let lines: Vec<String> = self.filtered_logs().iter().map(|e| e.text.clone()).collect();
        if lines.is_empty() {
            self.set_status("Logs", "Nothing to copy: the filter has no lines.", Tone::Warn);
            return;
        }
        let mut text = format!("{} — logs ({} lines)\r\n", theme::VERSION_LABEL, lines.len());
        for line in &lines {
            text.push_str(line);
            text.push_str("\r\n");
        }
        let count = lines.len();
        self.pending.push(External::CopyText(text));
        self.set_status("Logs", format!("Copied {count} log line(s) to the clipboard."), Tone::Ok);
    }

    fn do_relaunch(&mut self) {
        if !self.can_play() {
            self.set_status("Logs", "A launch is already running.", Tone::Warn);
            return;
        }
        self.start_launch_job(self.quickplay_args());
    }

    // -- per-profile launch override actions ---------------------------------

    /// Run `apply` on the selected profile's override, capturing the effective options
    /// first when the profile has none yet. Returns false when no profile is selected.
    fn with_profile_override<F: FnOnce(&mut ProfileLaunchOptions)>(&mut self, apply: F) -> bool {
        let Some(index) = self.selected_profile.filter(|i| *i < self.profiles.len()) else {
            return false;
        };
        let name = self.profiles[index].entry.name.clone();
        if !self.config.profile_overrides.contains_key(&name) {
            let captured =
                ProfileLaunchOptions::capture(&self.config, self.lunar_defaults.allocated_memory_mb);
            self.config.profile_overrides.insert(name.clone(), captured);
            self.config.profile_name = name.clone();
        }
        if let Some(options) = self.config.profile_overrides.get_mut(&name) {
            apply(options);
            options.sanitize();
        }
        true
    }

    fn require_profile(&mut self) -> bool {
        if self.selected_profile.filter(|i| *i < self.profiles.len()).is_some() {
            true
        } else {
            self.set_status("Profiles", "Select a profile first.", Tone::Warn);
            false
        }
    }

    fn step_profile_memory(&mut self, delta: i32) {
        if !self.require_profile() {
            return;
        }
        let current = self
            .selected_profile_override()
            .and_then(|options| options.memory_mb)
            .unwrap_or_else(|| self.effective_memory_mb());
        let next = step_memory(current, delta);
        if self.with_profile_override(|options| options.memory_mb = Some(next)) {
            self.persist(&format!("Profile heap set to {next} MB."));
        }
    }

    fn step_profile_width(&mut self, delta: i32) {
        if !self.require_profile() {
            return;
        }
        let current = self
            .selected_profile_override()
            .and_then(|options| options.width)
            .unwrap_or(self.config.resolution.width);
        let current = if current == 0 { 1280 } else { current };
        let next = step_clamped(current, delta, GAME_WIDTH_MIN, GAME_WIDTH_MAX, GAME_RES_STEP);
        if self.with_profile_override(|options| options.width = Some(next)) {
            self.persist(&format!("Profile width set to {next}."));
        }
    }

    fn step_profile_height(&mut self, delta: i32) {
        if !self.require_profile() {
            return;
        }
        let current = self
            .selected_profile_override()
            .and_then(|options| options.height)
            .unwrap_or(self.config.resolution.height);
        let current = if current == 0 { 720 } else { current };
        let next = step_clamped(current, delta, GAME_HEIGHT_MIN, GAME_HEIGHT_MAX, GAME_RES_STEP);
        if self.with_profile_override(|options| options.height = Some(next)) {
            self.persist(&format!("Profile height set to {next}."));
        }
    }

    fn toggle_profile_fullscreen(&mut self) {
        if !self.require_profile() {
            return;
        }
        let current = self
            .selected_profile_override()
            .and_then(|options| options.fullscreen)
            .unwrap_or(self.config.resolution.fullscreen);
        if self.with_profile_override(|options| options.fullscreen = Some(!current)) {
            self.persist(&format!("Profile fullscreen {}.", if current { "off" } else { "on" }));
        }
    }

    fn toggle_profile_options_editor(&mut self) {
        if self.selected_profile_override().is_none() {
            self.set_status(
                "Profiles",
                "Turn on Use profile first, then edit its overrides.",
                Tone::Warn,
            );
            return;
        }
        self.profile_options_editor = !self.profile_options_editor;
        if self.profile_options_editor {
            self.profile_extra_args_input = self
                .selected_profile_override()
                .and_then(|options| options.extra_jvm_args.clone())
                .unwrap_or_default();
        } else if self.focus == Some(Field::ProfileExtraJvmArgs) {
            self.focus = None;
        }
    }

    fn commit_profile_extra_args(&mut self) {
        if self.selected_profile.is_none() {
            return;
        }
        let text = self.profile_extra_args_input.clone();
        let value = if text.trim().is_empty() {
            None
        } else {
            Some(launch_options::cap_jvm_args_text(&text))
        };
        let saved = value.clone();
        if self.with_profile_override(|options| options.extra_jvm_args = value) {
            self.persist(&format!(
                "Profile extra JVM args {}.",
                if saved.is_some() { "saved" } else { "cleared" }
            ));
        }
    }

    /// Enable/disable the selected profile's launch override. Enabling captures the current
    /// effective options and also makes that profile the launcher's profile, so the override
    /// is what the next launch resolves.
    fn toggle_profile_options(&mut self) {
        let Some(index) = self.selected_profile.filter(|i| *i < self.profiles.len()) else {
            self.set_status("Profiles", "Select a profile first.", Tone::Warn);
            return;
        };
        let name = self.profiles[index].entry.name.clone();
        if self.config.profile_overrides.remove(&name).is_some() {
            self.profile_options_editor = false;
            self.persist(&format!("Per-profile launch options off for \"{name}\"."));
            return;
        }
        let captured = ProfileLaunchOptions::capture(&self.config, self.lunar_defaults.allocated_memory_mb);
        self.profile_extra_args_input = captured.extra_jvm_args.clone().unwrap_or_default();
        self.config.profile_overrides.insert(name.clone(), captured);
        self.config.profile_name = name.clone();
        self.profile_options_editor = true;
        self.persist(&format!(
            "Per-profile launch options on for \"{name}\" (captured the current options)."
        ));
    }

    /// Heap the next launch will use: profile override > global setting > Lunar > 2048.
    pub fn effective_memory_mb(&self) -> u32 {
        self.resolved_launch_options().memory_mb
    }

    /// Fully resolved launch options for the current profile.
    pub fn resolved_launch_options(&self) -> launch_options::LaunchOptions {
        launch_options::resolve_launch_options(
            &self.config,
            self.config.profile_overrides.get(self.config.profile_name.trim()),
            self.lunar_defaults.allocated_memory_mb,
        )
    }

    /// True when the selected profile has a stored launch override.
    pub fn selected_profile_override(&self) -> Option<&ProfileLaunchOptions> {
        let index = self.selected_profile?;
        let name = &self.profiles.get(index)?.entry.name;
        self.config.profile_overrides.get(name)
    }

    fn open_folder(&mut self, dir: PathBuf, label: &str) {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.set_status(
                "Error",
                format!("Could not create {label} at {}: {e}", dir.display()),
                Tone::Error,
            );
            return;
        }
        self.pending.push(External::OpenPath(dir.clone()));
        self.set_status(
            "Launcher",
            format!("Opened {label}: {}", dir.display()),
            Tone::Info,
        );
    }

    fn persist(&mut self, ok_message: &str) {
        self.config.sanitize();
        match self.config.save(&self.paths.own) {
            Ok(()) => {
                let msg = format!("{ok_message} Saved to {}.", self.paths.own.display());
                self.set_status("Settings", msg, Tone::Ok);
            }
            Err(e) => self.set_status(
                "Error",
                format!("Could not save {}: {e}", self.paths.own.display()),
                Tone::Error,
            ),
        }
    }

    // -- painting -----------------------------------------------------------

    fn compute_layout(&self, r: &Renderer, w: i32, h: i32) -> Layout {
        let m = r.metrics();
        let top_h = m.px(theme::TOPBAR_H);
        let pad = m.px(theme::CONTENT_PAD);
        let top_bar = Rect::new(0, 0, w, top_h);
        let content = Rect::new(0, top_bar.bottom(), w, (h - top_bar.bottom()).max(0));
        let inner = content.inset(pad, pad);
        Layout {
            w,
            h,
            m,
            top_bar,
            content,
            inner,
        }
    }

    /// Paint one frame into `r`. Rebuilds the hit-region table from the same layout pass.
    pub fn paint(&mut self, r: &mut Renderer, w: i32, h: i32) {
        self.hits.clear();
        self.version_chip_rect = None;
        self.profile_chip_rect = None;
        self.topbar = None;
        r.clear(theme::BG);
        let layout = self.compute_layout(r, w, h);
        self.paint_top_bar(r, &layout);
        let saved = r.push_clip(layout.content);
        match self.screen {
            Screen::Home => self.paint_home(r, &layout),
            Screen::Profiles => self.paint_profiles(r, &layout),
            Screen::Servers => self.paint_servers(r, &layout),
            Screen::Logs => self.paint_logs(r, &layout),
            Screen::Settings => self.paint_settings(r, &layout),
        }
        r.pop_clip(saved);
        if self.version_menu_open && self.screen == Screen::Home {
            self.paint_version_menu(r, &layout);
        }
        if self.profile_menu_open && self.screen == Screen::Home {
            self.paint_profile_menu(r, &layout);
        }
        if self.inbox_open {
            self.paint_inbox_popover(r);
        }
        if self.drawer_open {
            self.paint_accounts_drawer(r, &layout);
        }
        self.paint_rail_tooltip(r);
        self.layout = Some(layout);
    }

    fn register(&mut self, rect: Rect, action: Action) {
        self.hits.push(Hit { rect, action });
    }

    fn button_state(&self, action: &Action) -> (bool, bool) {
        let hovered = self.hover.as_ref() == Some(action);
        let pressed = hovered && self.pressed.as_ref() == Some(action);
        (hovered, pressed)
    }

    fn button(
        &mut self,
        r: &mut Renderer,
        rect: Rect,
        label: &str,
        kind: ButtonKind,
        role: FontRole,
        action: Action,
    ) {
        let m = r.metrics();
        let (hovered, pressed) = self.button_state(&action);
        let radius = m.px(theme::RADIUS_BUTTON);
        match kind {
            ButtonKind::Primary => {
                let bg = r.interactive_fill(
                    theme::ACCENT,
                    theme::ACCENT_HOVER,
                    theme::ACCENT_PRESSED,
                    hovered,
                    pressed,
                );
                r.fill_round_rect(rect, radius, bg);
                r.text(label, rect, role, theme::BG, Align::Center);
            }
            ButtonKind::Secondary => {
                let bg = r.interactive_fill(
                    theme::RAISED,
                    theme::HOVER,
                    theme::HOVER,
                    hovered,
                    pressed,
                );
                r.round_rect(rect, radius, bg, Some(theme::BORDER));
                r.text(label, rect, role, theme::TEXT, Align::Center);
            }
            ButtonKind::Ghost => {
                if hovered || pressed {
                    r.fill_round_rect(
                        rect,
                        radius,
                        if pressed { theme::RAISED } else { theme::HOVER },
                    );
                }
                let fg = if hovered || pressed {
                    theme::TEXT
                } else {
                    theme::TEXT_DIM
                };
                r.text(label, rect, role, fg, Align::Center);
            }
        }
        self.register(rect, action);
    }

    fn button_width(&mut self, r: &mut Renderer, label: &str) -> i32 {
        let m = r.metrics();
        r.text_width(label, FontRole::BodySemibold) + m.px(28)
    }

    fn paint_card(&mut self, r: &mut Renderer, rect: Rect) {
        let radius = r.metrics().px(theme::RADIUS_CARD);
        r.round_rect(rect, radius, theme::PANEL, Some(theme::BORDER));
    }

    fn paint_top_bar(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let bar = l.top_bar;
        r.fill_rect(bar, theme::TOPBAR_BG);
        r.line(bar.x, bar.bottom() - 1, bar.right(), bar.bottom() - 1, theme::BORDER_SOFT);

        // Brand: the extracted Lunar wordmark when present, else the vector mark.
        let pad = m.px(theme::TOPBAR_PAD_L);
        let assets = lunar_assets::ui();
        let logo_h = m.px(26).min((bar.h - m.px(10)).max(m.px(12)));
        let mut brand_right = bar.x + pad;
        let mut drew_wordmark = false;
        if let Some(wordmark) = &assets.logo_wordmark {
            let aspect = wordmark.width.max(1) as f32 / wordmark.height.max(1) as f32;
            let logo_w = ((logo_h as f32) * aspect).round() as i32;
            let rect = Rect::new(bar.x + pad, bar.y + (bar.h - logo_h) / 2, logo_w, logo_h);
            if r.draw_rgba(wordmark, rect, RgbaFit::Contain) {
                brand_right = rect.right();
                drew_wordmark = true;
            }
        }
        if !drew_wordmark {
            let logo_size = m.px(24);
            let logo = Rect::new(
                bar.x + pad,
                bar.y + (bar.h - logo_size) / 2,
                logo_size,
                logo_size,
            );
            r.fill_round_rect(logo, m.px(7), theme::ACCENT);
            let hole = m.px(9);
            r.fill_round_rect(
                Rect::new(
                    logo.x + (logo.w - hole) / 2,
                    logo.y + (logo.h - hole) / 2 - m.px(1),
                    hole,
                    hole,
                ),
                m.px(4),
                theme::TOPBAR_BG,
            );
            r.fill_circle(logo.right() - m.px(5), logo.y + m.px(6), m.px(2), theme::TOPBAR_BG);
            let brand_x = logo.right() + m.px(10);
            let brand_w = r.text_width(theme::BRAND, FontRole::Brand);
            r.text(
                theme::BRAND,
                Rect::new(brand_x, bar.y, brand_w + m.px(4), bar.h),
                FontRole::Brand,
                theme::TEXT,
                Align::Left,
            );
            brand_right = brand_x + brand_w;
        }
        let account_label = self.active_account_label();
        let account_w =
            m.px(34) + r.text_width(&account_label, FontRole::BodySemibold) + m.px(36);
        let top = topbar_layout(bar, m, brand_right, account_w);
        self.topbar = Some(top);

        for (entry, chip) in RailEntry::ALL.iter().zip(top.chips) {
            self.paint_rail_chip(r, chip, *entry);
        }
        self.paint_account_chip(r, top.account, &account_label);
        self.paint_inbox_button(r, top.inbox);
        for (control, rect) in top.controls() {
            self.paint_window_control(r, rect, control);
        }
    }

    /// One 28x28 rail chip: Lunar glyph, active tint, dimmed when the surface
    /// is missing from this build.
    fn paint_rail_chip(&mut self, r: &mut Renderer, chip: Rect, entry: RailEntry) {
        let m = r.metrics();
        let action = match entry.screen() {
            Some(screen) => Action::Nav(screen),
            None => Action::RailUnavailable(entry),
        };
        let active = entry.screen() == Some(self.screen);
        let (hovered, pressed) = self.button_state(&action);
        let radius = m.px(theme::ICON_BTN_RADIUS);
        if active {
            r.fill_round_rect(chip, radius, theme::ACCENT_SOFT);
        } else if hovered || pressed {
            r.fill_round_rect(
                chip,
                radius,
                if pressed { theme::RAISED } else { theme::HOVER },
            );
        }
        let icon = chip.inset(m.px(5), m.px(5));
        let color = if !entry.available() {
            theme::TEXT_MUTED
        } else if active {
            theme::ACCENT
        } else if hovered {
            theme::TEXT
        } else {
            theme::TEXT_DIM
        };
        let drew = entry
            .screen()
            .and_then(nav_asset)
            .map(|img| r.draw_rgba_tinted(img, icon, RgbaFit::Contain, color, 255))
            .unwrap_or(false);
        if !drew {
            match entry.screen() {
                Some(screen) => paint_nav_icon(r, screen, icon, color),
                None => paint_entry_glyph(r, entry, icon, color),
            }
        }
        self.register(chip, action);
    }

    fn paint_account_chip(&mut self, r: &mut Renderer, chip: Rect, account_label: &str) {
        let m = r.metrics();
        let assets = lunar_assets::ui();
        let (hovered, pressed) = self.button_state(&Action::AccountChip);
        let chip_bg = r.interactive_fill(
            theme::RAISED,
            theme::HOVER,
            theme::HOVER,
            hovered,
            pressed,
        );
        let chip_radius = chip.h / 2;
        r.round_rect(chip, chip_radius, chip_bg, Some(theme::BORDER));
        let avatar_size = m.px(22);
        let avatar = Rect::new(
            chip.x + m.px(6),
            chip.y + (chip.h - avatar_size) / 2,
            avatar_size,
            avatar_size,
        );
        if let Some(icon) = &assets.account_icon {
            r.fill_round_rect(avatar, m.px(5), theme::RAISED);
            r.draw_rgba(icon, avatar.inset(m.px(2), m.px(2)), RgbaFit::Contain);
        } else {
            r.fill_circle(
                avatar.x + avatar.w / 2,
                avatar.y + avatar.h / 2,
                avatar.w / 2,
                theme::ACCENT,
            );
        }
        r.fill_circle(
            avatar.right() - m.px(1),
            avatar.bottom() - m.px(1),
            m.px(3),
            theme::SUCCESS,
        );
        let name_x = avatar.right() + m.px(8);
        let name_w = r.text_width(account_label, FontRole::BodySemibold);
        r.text(
            account_label,
            Rect::new(name_x, chip.y, name_w + m.px(2), chip.h),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        // Chevron "v".
        let cx = chip.right() - m.px(16);
        let cy = chip.y + chip.h / 2;
        let arm = m.px(4);
        let drop = m.px(2);
        r.line(cx - arm, cy - drop, cx, cy + drop, theme::TEXT_DIM);
        r.line(cx, cy + drop, cx + arm, cy - drop, theme::TEXT_DIM);
        self.register(chip, Action::AccountChip);
    }

    /// Bell button; opens the inbox placeholder popover.
    fn paint_inbox_button(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        let action = Action::ToggleInbox;
        let (hovered, pressed) = self.button_state(&action);
        if self.inbox_open || hovered || pressed {
            r.fill_round_rect(
                rect,
                m.px(theme::ICON_BTN_RADIUS),
                if pressed { theme::RAISED } else { theme::HOVER },
            );
        }
        let color = if self.inbox_open || hovered {
            theme::TEXT
        } else {
            theme::TEXT_DIM
        };
        let cx = rect.x + rect.w / 2;
        let cy = rect.y + rect.h / 2;
        // Dome, rim and clapper.
        r.fill_round_rect(
            Rect::new(cx - m.px(5), cy - m.px(5), m.px(10), m.px(8)),
            m.px(4),
            color,
        );
        r.line(cx - m.px(7), cy + m.px(3), cx + m.px(7), cy + m.px(3), color);
        r.fill_circle(cx, cy + m.px(5), m.px(1).max(1), color);
        // Unread placeholder dot.
        r.fill_circle(cx + m.px(6), cy - m.px(6), m.px(2), theme::ACCENT);
        self.register(rect, action);
    }

    /// Custom caption buttons; the window has no native caption.
    fn paint_window_control(&mut self, r: &mut Renderer, rect: Rect, control: WindowControl) {
        let m = r.metrics();
        let action = Action::Window(control);
        let (hovered, pressed) = self.button_state(&action);
        if hovered || pressed {
            let bg = match control {
                WindowControl::Close => theme::DANGER,
                _ if pressed => theme::RAISED,
                _ => theme::HOVER,
            };
            r.fill_rect(rect, bg);
        }
        let color = if control == WindowControl::Close && (hovered || pressed) {
            theme::TEXT
        } else {
            theme::TEXT_DIM
        };
        let cx = rect.x + rect.w / 2;
        let cy = rect.y + rect.h / 2;
        let s = m.px(5);
        match control {
            WindowControl::Minimize => r.line(cx - s, cy, cx + s, cy, color),
            WindowControl::Maximize => {
                if self.maximized {
                    stroke_rect(
                        r,
                        Rect::new(cx - s + m.px(2), cy - s, s * 2 - m.px(2), s * 2 - m.px(2)),
                        color,
                    );
                    stroke_rect(
                        r,
                        Rect::new(cx - s, cy - s + m.px(2), s * 2 - m.px(2), s * 2 - m.px(2)),
                        color,
                    );
                } else {
                    stroke_rect(r, Rect::new(cx - s, cy - s, s * 2, s * 2), color);
                }
            }
            WindowControl::Close => {
                r.line(cx - s, cy - s, cx + s, cy + s, color);
                r.line(cx + s, cy - s, cx - s, cy + s, color);
            }
        }
        self.register(rect, action);
    }

    /// Inbox placeholder: Lunar's bell surface, empty until notifications exist.
    fn paint_inbox_popover(&mut self, r: &mut Renderer) {
        let Some(top) = self.topbar else { return };
        let m = r.metrics();
        let rect = Rect::new(
            (top.inbox.right() - m.px(280)).max(m.px(8)),
            top.bar.bottom() + m.px(6),
            m.px(280),
            m.px(112),
        );
        r.round_rect(
            rect,
            m.px(theme::RADIUS_MD),
            theme::SURFACE_NOTIFICATION,
            Some(theme::BORDER),
        );
        let pad = m.px(14);
        let x = rect.x + pad;
        let w = rect.w - pad * 2;
        r.text(
            "Inbox",
            Rect::new(x, rect.y + m.px(10), w, m.px(18)),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        r.text(
            "No new notifications.",
            Rect::new(x, rect.y + m.px(32), w, m.px(16)),
            FontRole::Caption,
            theme::TEXT_DIM,
            Align::Left,
        );
        r.text(
            "Lunar's bell, toasts and download queue land here.",
            Rect::new(x, rect.y + m.px(50), w, m.px(16)),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
        r.text(
            theme::VERSION_LABEL,
            Rect::new(x, rect.y + m.px(82), w, m.px(16)),
            FontRole::Micro,
            theme::TEXT_MUTED,
            Align::Left,
        );
    }

    /// Tooltip under a dimmed rail entry (the Lunar icon rail explains gaps).
    fn paint_rail_tooltip(&mut self, r: &mut Renderer) {
        let entry = match self.hover.as_ref() {
            Some(Action::RailUnavailable(entry)) => *entry,
            _ => return,
        };
        let (Some(top), Some(text)) = (self.topbar, entry.tooltip()) else {
            return;
        };
        let Some(index) = RailEntry::ALL.iter().position(|e| *e == entry) else {
            return;
        };
        let chip = top.chips[index];
        let m = r.metrics();
        let tw = r.text_width(text, FontRole::Caption);
        let w = tw + m.px(20);
        let rect = Rect::new(
            chip.x
                .min(top.bar.right() - w - m.px(8))
                .max(m.px(8)),
            top.bar.bottom() + m.px(6),
            w,
            m.px(24),
        );
        r.fill_round_rect(rect, m.px(theme::RADIUS_SM), theme::SURFACE_CONTEXT_MENU);
        r.text(text, rect, FontRole::Caption, theme::TEXT, Align::Center);
    }

    fn paint_screen_header(&mut self, r: &mut Renderer, l: &Layout, title: &str, subtitle: &str) -> i32 {
        let m = l.m;
        let inner = l.inner;
        let head_h = m.px(30);
        r.text(
            title,
            Rect::new(inner.x, inner.y, inner.w, head_h),
            FontRole::Heading,
            theme::TEXT,
            Align::Left,
        );
        let sub_h = m.px(16);
        let sub_y = inner.y + head_h + m.px(2);
        r.text(
            subtitle,
            Rect::new(inner.x, sub_y, inner.w, sub_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
        sub_y + sub_h + m.px(14)
    }

    /// Section eyebrow: optional Lunar glyph prefix, then the accent label.
    fn paint_eyebrow(&self, r: &mut Renderer, rect: Rect, label: &str, icon: Option<&RgbaImage>) {
        let m = r.metrics();
        let mut x = rect.x;
        if let Some(img) = icon {
            let s = m.px(12);
            if r.draw_rgba_tinted(
                img,
                Rect::new(x, rect.y + (rect.h - s) / 2, s, s),
                RgbaFit::Contain,
                theme::ACCENT,
                255,
            ) {
                x += s + m.px(6);
            }
        }
        r.text(
            label,
            Rect::new(x, rect.y, (rect.right() - x).max(0), rect.h),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );
    }

    fn paint_disabled_button(&mut self, r: &mut Renderer, rect: Rect, label: &str, role: FontRole) {
        let m = r.metrics();
        let radius = m.px(theme::RADIUS_BUTTON);
        r.round_rect(rect, radius, theme::RAISED, Some(theme::BORDER_SOFT));
        r.text(label, rect, role, theme::TEXT_MUTED, Align::Center);
    }

    fn chip_button(
        &mut self,
        r: &mut Renderer,
        rect: Rect,
        label: &str,
        active: bool,
        action: Action,
    ) {
        let m = r.metrics();
        let (hovered, pressed) = self.button_state(&action);
        let (bg, fg) = if active {
            let bg = r.interactive_fill(
                theme::ACCENT,
                theme::ACCENT_HOVER,
                theme::ACCENT_PRESSED,
                hovered,
                pressed,
            );
            (bg, theme::BG)
        } else {
            let bg = r.interactive_fill(
                theme::RAISED,
                theme::HOVER,
                theme::HOVER,
                hovered,
                pressed,
            );
            (bg, theme::TEXT)
        };
        let radius = m.px(theme::RADIUS_BUTTON);
        r.round_rect(rect, radius, bg, if active { None } else { Some(theme::BORDER) });
        r.text(label, rect, FontRole::BodySemibold, fg, Align::Center);
        self.register(rect, action);
    }

    fn state_pill(&self) -> (&'static str, COLORREF) {
        match &self.launch {
            LaunchState::Idle => ("READY", theme::SUCCESS),
            LaunchState::Preparing { .. } => ("PREPARING", theme::ACCENT),
            LaunchState::Launching { .. } => ("LAUNCHING", theme::ACCENT),
            LaunchState::Running { .. } => ("RUNNING", theme::SUCCESS),
            LaunchState::Exiting { .. } => ("STOPPING", theme::WARNING),
            LaunchState::Exited { cancelled: true, .. } => ("STOPPED", theme::TEXT_DIM),
            LaunchState::Exited { .. } => ("EXITED", theme::WARNING),
            LaunchState::Failed { .. } => ("FAILED", theme::DANGER),
        }
    }

    fn session_clock_text(&self) -> String {
        match &self.launch {
            LaunchState::Idle => "no session".to_string(),
            LaunchState::Preparing { started, .. } | LaunchState::Launching { started } => {
                format_mmss(started.elapsed().as_secs())
            }
            LaunchState::Running { started, .. } | LaunchState::Exiting { started, .. } => {
                format_mmss(started.elapsed().as_secs())
            }
            LaunchState::Exited { secs, .. } => format_mmss(*secs as u64),
            LaunchState::Failed { .. } => "failed".to_string(),
        }
    }

    fn progress_caption(&self) -> String {
        match &self.launch {
            LaunchState::Preparing {
                stage, progress, ..
            } => match progress {
                Some((done, total)) if *total > 0 => progress_text(*stage, *done, *total),
                _ => format!("{} — {}", stage.label(), stage_blurb(*stage)),
            },
            LaunchState::Launching { .. } => "Spawn — starting the JVM…".to_string(),
            LaunchState::Running { pid, java, .. } => {
                format!("Running — pid {pid} · {}", short_java(java))
            }
            LaunchState::Exiting { pid, .. } => format!("Stopping — terminating pid {pid}…"),
            _ => String::new(),
        }
    }

    fn paint_home(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let inner = l.inner;

        // ---- deep-link banner (one line; click dismisses) -------------------
        let mut top = inner.y;
        if let Some((tone, message)) = self.deeplink_notice.clone() {
            let banner_h = m.px(34);
            let banner = Rect::new(inner.x, top, inner.w, banner_h);
            let radius = m.px(theme::RADIUS_BUTTON);
            r.round_rect(banner, radius, theme::RAISED, Some(tone_color(tone)));
            let dot_r = m.px(4);
            let dot_cx = banner.x + m.px(14) + dot_r;
            r.fill_circle(dot_cx, banner.y + banner.h / 2, dot_r, tone_color(tone));
            let hint = "dismiss";
            let hint_w = r.text_width(hint, FontRole::Caption);
            let text_x = dot_cx + dot_r + m.px(10);
            r.text(
                &message,
                Rect::new(
                    text_x,
                    banner.y,
                    (banner.right() - m.px(12) - hint_w - m.px(10) - text_x).max(0),
                    banner.h,
                ),
                FontRole::Body,
                theme::TEXT,
                Align::Left,
            );
            r.text(
                hint,
                Rect::new(
                    banner.right() - m.px(12) - hint_w,
                    banner.y,
                    hint_w + m.px(2),
                    banner.h,
                ),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Right,
            );
            self.register(banner, Action::DismissDeepLink);
            top = banner.bottom() + m.px(10);
        }

        if let Some(pill) = self.paint_running_pill(r, inner, top) {
            top = pill.bottom() + m.px(10);
        }

        let Some(bands) = home_bands(inner, top, m) else {
            return;
        };
        if bands.hero.h >= m.px(120) {
            let (launch, friends) = home_hero_split(bands.hero, m);
            self.paint_home_hero(r, l, launch);
            if let Some(friends) = friends {
                self.paint_home_friends(r, friends);
            }
        }
        if let Some(cards) = bands.cards {
            if matches!(self.launch, LaunchState::Failed { .. }) {
                self.paint_failure_card(r, cards);
            } else if cards.w >= m.px(480) {
                let gap = m.px(theme::CARD_GAP);
                let card_w = (cards.w - gap * 2) / 3;
                self.paint_news_card(r, Rect::new(cards.x, cards.y, card_w, cards.h));
                self.paint_servers_card(
                    r,
                    Rect::new(cards.x + card_w + gap, cards.y, card_w, cards.h),
                );
                self.paint_profiles_card(
                    r,
                    Rect::new(
                        cards.x + (card_w + gap) * 2,
                        cards.y,
                        cards.w - (card_w + gap) * 2,
                        cards.h,
                    ),
                );
            } else {
                let half = (cards.w - m.px(theme::CARD_GAP)) / 2;
                self.paint_news_card(r, Rect::new(cards.x, cards.y, half, cards.h));
                self.paint_servers_card(
                    r,
                    Rect::new(
                        cards.x + half + m.px(theme::CARD_GAP),
                        cards.y,
                        cards.w - half - m.px(theme::CARD_GAP),
                        cards.h,
                    ),
                );
            }
        }
        self.paint_home_footer(r, l, bands.footer);
    }

    /// Top pill summarising the running game instance; returns the band it used
    /// so Home shifts its content below it.
    fn paint_running_pill(
        &mut self,
        r: &mut Renderer,
        inner: Rect,
        top: i32,
    ) -> Option<Rect> {
        let (label, dot_color) = self.running_pill_text()?;
        let m = r.metrics();
        let band = Rect::new(inner.x, top, inner.w, m.px(RUNNING_PILL_H));
        let label_w = r.text_width(&label, FontRole::CaptionSemibold);
        let pill = running_pill_rect(band, m, label_w);
        r.round_rect(
            pill,
            m.px(RUNNING_PILL_RADIUS),
            theme::SURFACE_NOTIFICATION,
            Some(theme::BORDER),
        );
        let dot_r = m.px(4);
        let dot_cx = pill.x + m.px(14) + dot_r;
        r.fill_circle(dot_cx, pill.y + pill.h / 2, dot_r, dot_color);
        r.text(
            &label,
            Rect::new(dot_cx + dot_r + m.px(8), pill.y, label_w + m.px(2), pill.h),
            FontRole::CaptionSemibold,
            theme::TEXT_DIM,
            Align::Left,
        );
        // Trailing chevron: the pill opens the Logs tab.
        let cx = pill.right() - m.px(14);
        let cy = pill.y + pill.h / 2;
        let arm = m.px(3);
        r.line(cx - arm, cy - arm, cx, cy, theme::TEXT_MUTED);
        r.line(cx, cy, cx - arm, cy + arm, theme::TEXT_MUTED);
        self.register(pill, Action::Nav(Screen::Logs));
        Some(pill)
    }

    /// Friends pane beside the launch hero (research/124 §6.1 right column):
    /// presence rows from the local social store, placeholders when it is empty,
    /// and one action into the friends surface.
    fn paint_home_friends(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        let pad = m.px(16);
        self.paint_card(r, rect);
        let x = rect.x + pad;
        let w = (rect.w - pad * 2).max(0);
        let mut y = rect.y + pad;

        let eyebrow_h = m.px(16);
        self.paint_eyebrow(r, Rect::new(x, y, w / 2, eyebrow_h), "FRIENDS", None);
        let (tag, tag_color) = if self.social_error.is_some() {
            ("UNAVAILABLE", theme::WARNING)
        } else if self.home_friends.is_empty() {
            ("EMPTY", theme::TEXT_MUTED)
        } else {
            ("SOCIAL", theme::SUCCESS)
        };
        let tag_w = r.text_width(tag, FontRole::Micro);
        r.text(
            tag,
            Rect::new(x + w - tag_w, y, tag_w + m.px(2), eyebrow_h),
            FontRole::Micro,
            tag_color,
            Align::Right,
        );
        y += eyebrow_h + m.px(8);

        let action_h = m.px(28);
        let rows_bottom = rect.bottom() - pad - action_h - m.px(8);
        let row_h = m.px(36);
        for row in self.friend_rows() {
            if y + row_h > rows_bottom {
                break;
            }
            let dot = if row.placeholder {
                theme::BORDER
            } else if row.online {
                match row.status.as_str() {
                    "away" => theme::WARNING,
                    "busy" => theme::DANGER,
                    _ => theme::SUCCESS,
                }
            } else {
                theme::TEXT_MUTED
            };
            r.fill_circle(x + m.px(4), y + m.px(9), m.px(3), dot);
            let name_color = if row.placeholder {
                theme::TEXT_MUTED
            } else {
                theme::TEXT
            };
            let text_w = (w - m.px(14)).max(0);
            r.text(
                &row.name,
                Rect::new(x + m.px(14), y, text_w, m.px(18)),
                FontRole::BodySemibold,
                name_color,
                Align::Left,
            );
            let status = r.ellipsize(&row.status, text_w, FontRole::Caption);
            r.text(
                &status,
                Rect::new(x + m.px(14), y + m.px(16), text_w, m.px(14)),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Left,
            );
            y += row_h;
        }

        let add = Rect::new(x, rect.bottom() - pad - action_h, w, action_h);
        self.button(
            r,
            add,
            "Add friend",
            ButtonKind::Ghost,
            FontRole::CaptionSemibold,
            Action::RailUnavailable(RailEntry::Satellite),
        );
    }

    /// Lunar-style hero: splash/panorama art, account widget, launch action and quick links.
    fn paint_home_hero(&mut self, r: &mut Renderer, l: &Layout, hero: Rect) {
        let m = l.m;
        let pad = m.px(24);
        let radius = m.px(theme::RADIUS_LARGE);

        r.fill_round_rect(hero, radius, theme::LUNAR_TEAL);
        if let Some(art) = home_backdrop() {
            let saved = r.push_clip(hero);
            r.draw_rgba(art, hero, RgbaFit::Cover);
            r.pop_clip(saved);
            r.fill_rect_alpha(hero, theme::BG, 140);
            let lower = Rect::new(hero.x, hero.y + hero.h / 3, hero.w, hero.h - hero.h / 3);
            r.fill_rect_alpha(lower, theme::PANEL, 110);
        }
        r.stroke_round_rect(hero, radius, theme::BORDER, 1);

        let version = self.config.version_id.clone();
        let profile = self.config.profile_name.clone();
        let name = self.active_account_label();
        let agent = if self.config.java.agent_enabled {
            "agent on"
        } else {
            "agent off"
        };
        let memory = self.effective_memory_mb();
        let resolution = self.config.resolution_summary();
        let quickplay = self.quickplay.as_ref().map(|s| s.label());
        let (pill_text, pill_dot) = self.state_pill();
        let (can_play, busy, cancelled) =
            (self.can_play(), self.launch_is_busy(), self.cancel_requested);
        let running = matches!(
            self.launch,
            LaunchState::Running { .. } | LaunchState::Exiting { .. }
        );
        let play_label = match &self.launch {
            LaunchState::Exited { .. } => "PLAY AGAIN",
            LaunchState::Failed { .. } => "RETRY",
            _ => "PLAY",
        };

        let assets = lunar_assets::ui();
        let top = hero.y + pad;
        let eyebrow_h = m.px(16);
        let account_h = m.px(46);
        let account_w = m.px(270).min((hero.w - pad * 2).max(0));
        let account = Rect::new(hero.right() - pad - account_w, top, account_w, account_h);
        let show_account = account_w >= m.px(180) && hero.h >= m.px(190);
        if show_account {
            self.paint_home_account_widget(r, account);
        }
        let eyebrow_w = if show_account {
            (account.x - m.px(12) - (hero.x + pad)).max(0)
        } else {
            (hero.w - pad * 2).max(0)
        };
        self.paint_eyebrow(
            r,
            Rect::new(hero.x + pad, top, eyebrow_w, eyebrow_h),
            "WELCOME BACK",
            assets.star_icon.as_ref(),
        );

        // Bottom-anchored launch band: action row, then quick links + state pill.
        let quick_h = m.px(26);
        let btn_h = m.px(52);
        let bottom_pad = m.px(18);
        let quick_y = hero.bottom() - bottom_pad - quick_h;
        let action_y = quick_y - m.px(10) - btn_h;

        let mut y = top + account_h + m.px(14);
        let title_h = m.px(40);
        if y + title_h <= action_y - m.px(6) {
            r.text(
                "Ready to play",
                Rect::new(hero.x + pad, y, hero.w - pad * 2, title_h),
                FontRole::Title,
                theme::TEXT,
                Align::Left,
            );
            y += title_h + m.px(2);
            let line_h = m.px(20);
            if y + line_h <= action_y - m.px(4) {
                r.text(
                    &format!("{name}  ·  Profile {profile}  ·  Minecraft {version}  ·  {agent}"),
                    Rect::new(hero.x + pad, y, hero.w - pad * 2, line_h),
                    FontRole::Body,
                    theme::TEXT_DIM,
                    Align::Left,
                );
                y += line_h + m.px(2);
            }
            let mut meta = format!("Heap {memory} MB  ·  {resolution}");
            if let Some(server) = &quickplay {
                meta.push_str("  ·  quickplay ");
                meta.push_str(server);
            }
            if y + m.px(18) <= action_y - m.px(4) {
                r.text(
                    &meta,
                    Rect::new(hero.x + pad, y, hero.w - pad * 2, m.px(18)),
                    FontRole::Caption,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
            }
        }

        if action_y >= top {
            let play = Rect::new(hero.x + pad, action_y, m.px(220), btn_h);
            if can_play {
                self.button(
                    r,
                    play,
                    play_label,
                    ButtonKind::Primary,
                    FontRole::Brand,
                    Action::Play,
                );
                if let Some(icon) = &assets.play_icon {
                    let s = m.px(15);
                    r.draw_rgba_tinted(
                        icon,
                        Rect::new(play.x + m.px(24), play.y + (play.h - s) / 2, s, s),
                        RgbaFit::Contain,
                        theme::BG,
                        255,
                    );
                }
            } else {
                self.paint_disabled_button(r, play, play_label, FontRole::Brand);
            }

            let mut next_x = play.right() + m.px(10);
            if busy {
                let stop_w = m.px(116).min((hero.right() - pad - next_x).max(0));
                if stop_w >= m.px(84) {
                    let stop = Rect::new(next_x, action_y, stop_w, btn_h);
                    if cancelled {
                        self.paint_disabled_button(r, stop, "STOPPING…", FontRole::BodySemibold);
                    } else if running {
                        self.button(
                            r,
                            stop,
                            "STOP",
                            ButtonKind::Secondary,
                            FontRole::BodySemibold,
                            Action::CancelLaunch,
                        );
                    } else {
                        self.button(
                            r,
                            stop,
                            "CANCEL",
                            ButtonKind::Secondary,
                            FontRole::BodySemibold,
                            Action::CancelLaunch,
                        );
                    }
                    next_x = stop.right() + m.px(10);
                }
            }

            let chip_w = m.px(132).min((hero.right() - pad - next_x).max(0));
            if chip_w >= m.px(90) {
                let chip = Rect::new(next_x, action_y, chip_w, btn_h);
                self.button(
                    r,
                    chip,
                    &format!("{version}  ▾"),
                    ButtonKind::Secondary,
                    FontRole::BodySemibold,
                    Action::VersionChip,
                );
                self.version_chip_rect = Some(chip);
                next_x = chip.right() + m.px(10);
            }
            let profile_w = m.px(152).min((hero.right() - pad - next_x).max(0));
            if profile_w >= m.px(100) {
                let chip = Rect::new(next_x, action_y, profile_w, btn_h);
                self.button(
                    r,
                    chip,
                    &format!("{profile}  ▾"),
                    ButtonKind::Secondary,
                    FontRole::BodySemibold,
                    Action::ProfileChip,
                );
                self.profile_chip_rect = Some(chip);
            }
        }

        if quick_y >= top {
            let mut qx = hero.x + pad;
            for screen in HOME_QUICK_LINKS {
                let label = screen.label();
                let w = (r.text_width(label, FontRole::BodySemibold) + m.px(28)).max(m.px(70));
                if qx + w > hero.right() - pad {
                    break;
                }
                self.chip_button(
                    r,
                    Rect::new(qx, quick_y, w, quick_h),
                    label,
                    false,
                    home_quick_link_action(screen),
                );
                qx += w + m.px(8);
            }
            let pill_w = m.px(36) + r.text_width(pill_text, FontRole::CaptionSemibold);
            let pill_x = hero.right() - pad - pill_w;
            if pill_x > qx + m.px(8) {
                let pill = Rect::new(pill_x, quick_y, pill_w, quick_h);
                r.round_rect(pill, quick_h / 2, theme::RAISED, Some(theme::BORDER));
                let dot_r = m.px(4);
                let dot_cx = pill.x + m.px(12) + dot_r;
                r.fill_circle(dot_cx, pill.y + pill.h / 2, dot_r, pill_dot);
                r.text(
                    pill_text,
                    Rect::new(dot_cx + dot_r + m.px(6), pill.y, pill.w, pill.h),
                    FontRole::CaptionSemibold,
                    theme::TEXT_DIM,
                    Align::Left,
                );
            }
        }
    }

    /// Account widget inside the hero: glyph avatar, Lunar display name and the account tier
    /// available in `accounts.json` (Xbox), with offline/guest states named explicitly.
    fn paint_home_account_widget(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        let action = Action::AccountChip;
        let (hovered, pressed) = self.button_state(&action);
        let bg = r.interactive_fill(theme::PANEL, theme::HOVER, theme::HOVER, hovered, pressed);
        r.round_rect(rect, m.px(theme::RADIUS_BUTTON), bg, Some(theme::BORDER));

        let avatar = m.px(32);
        let avatar_rect = Rect::new(
            rect.x + m.px(8),
            rect.y + (rect.h - avatar) / 2,
            avatar,
            avatar,
        );
        r.fill_circle(
            avatar_rect.x + avatar / 2,
            avatar_rect.y + avatar / 2,
            avatar / 2,
            theme::ACCENT_SOFT,
        );
        r.text(
            &self.home_avatar_glyph(),
            avatar_rect,
            FontRole::BodySemibold,
            theme::ACCENT,
            Align::Center,
        );
        if let Some(icon) = &lunar_assets::ui().account_icon {
            let badge = m.px(14);
            let badge_rect = Rect::new(
                avatar_rect.right() - badge,
                avatar_rect.bottom() - badge,
                badge,
                badge,
            );
            r.fill_circle(
                badge_rect.x + badge / 2,
                badge_rect.y + badge / 2,
                badge / 2,
                theme::RAISED,
            );
            r.draw_rgba_tinted(
                icon,
                badge_rect.inset(m.px(2), m.px(2)),
                RgbaFit::Contain,
                theme::TEXT,
                255,
            );
        }

        let rank = self.home_account_rank();
        let rank_color = match rank.as_str() {
            "GUEST" | "OFFLINE" => theme::TEXT_MUTED,
            _ => theme::LUNAR_GOLD,
        };
        let text_x = avatar_rect.right() + m.px(10);
        let text_w = (rect.right() - m.px(28) - text_x).max(0);
        r.text(
            &self.active_account_label(),
            Rect::new(text_x, rect.y + m.px(7), text_w, m.px(18)),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        r.text(
            &rank,
            Rect::new(text_x, rect.y + m.px(24), text_w, m.px(14)),
            FontRole::CaptionSemibold,
            rank_color,
            Align::Left,
        );
        let cx = rect.right() - m.px(16);
        let cy = rect.y + rect.h / 2;
        let arm = m.px(4);
        let drop = m.px(2);
        r.line(cx - arm, cy - drop, cx, cy + drop, theme::TEXT_DIM);
        r.line(cx, cy + drop, cx + arm, cy - drop, theme::TEXT_DIM);
        self.register(rect, action);
    }

    /// Latest-news card: a hero post plus feed rows from the local `news.json`
    /// when it exists, otherwise the labelled static server ticker.
    fn paint_news_card(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        let pad = m.px(16);
        self.paint_card(r, rect);
        let x = rect.x + pad;
        let w = (rect.w - pad * 2).max(0);
        let mut y = rect.y + pad;

        let eyebrow_h = m.px(16);
        self.paint_eyebrow(
            r,
            Rect::new(x, y, (w - m.px(96)).max(0), eyebrow_h),
            "LATEST NEWS",
            nav_asset(Screen::Home),
        );
        let tag = self.home_news_tag();
        let tag_w = r.text_width(tag, FontRole::Micro);
        let tag_color = match tag {
            "NEWS.JSON" => theme::SUCCESS,
            "NEWS ERROR" => theme::WARNING,
            _ => theme::TEXT_MUTED,
        };
        r.text(
            tag,
            Rect::new(x + w - tag_w, y, tag_w + m.px(2), eyebrow_h),
            FontRole::Micro,
            tag_color,
            Align::Right,
        );
        let posts = self.home_news.clone();
        let error = self.home_news_error.clone();
        y += eyebrow_h + m.px(7);

        // The open action keeps the slot the old ticker card gave it.
        let open_y = rect.bottom() - pad - m.px(24);
        if let Some(post) = posts.first() {
            let hero_h = m
                .px(56)
                .min((open_y - m.px(6) - m.px(18) - y).max(m.px(30)));
            let hero = Rect::new(x, y, w, hero_h);
            r.round_rect(hero, m.px(theme::RADIUS_SM), theme::RAISED, Some(theme::BORDER));
            r.fill_round_rect(
                Rect::new(hero.x, hero.y, m.px(3), hero.h),
                m.px(2),
                theme::ACCENT,
            );
            let hx = hero.x + m.px(12);
            let hw = (hero.w - m.px(24)).max(0);
            if !post.tag.is_empty() {
                let chip_w = (r.text_width(&post.tag, FontRole::Micro) + m.px(12)).min(hw);
                let chip = Rect::new(hx, hero.y + m.px(6), chip_w, m.px(14));
                r.round_rect(chip, chip.h / 2, theme::ACCENT_SOFT, None);
                r.text(&post.tag, chip, FontRole::Micro, theme::ACCENT, Align::Center);
            }
            let title = r.ellipsize(&post.title, hw, FontRole::BodySemibold);
            r.text(
                &title,
                Rect::new(hx, hero.y + m.px(24), hw, m.px(18)),
                FontRole::BodySemibold,
                theme::TEXT,
                Align::Left,
            );
            if hero.h >= m.px(50) && !post.body.is_empty() {
                let body = r.ellipsize(&post.body, hw, FontRole::Caption);
                r.text(
                    &body,
                    Rect::new(hx, hero.y + m.px(40), hw, m.px(12)),
                    FontRole::Caption,
                    theme::TEXT_DIM,
                    Align::Left,
                );
            }
            y = hero.bottom() + m.px(6);
            let feed_h = m.px(18);
            for post in posts.iter().skip(1) {
                if y + feed_h > open_y - m.px(4) {
                    break;
                }
                r.fill_circle(x + m.px(3), y + feed_h / 2, m.px(2), theme::ACCENT);
                let line = r.ellipsize(&post.title, (w - m.px(12)).max(0), FontRole::Caption);
                r.text(
                    &line,
                    Rect::new(x + m.px(12), y, (w - m.px(12)).max(0), feed_h),
                    FontRole::Caption,
                    theme::TEXT_DIM,
                    Align::Left,
                );
                y += feed_h;
            }
        } else {
            let (live, mut lines) = self.home_news_lines();
            if let Some(error) = &error {
                lines.insert(0, format!("news.json: {error}"));
            }
            let line_h = m.px(18);
            for line in lines.iter().take(2) {
                if y + line_h > open_y - m.px(4) {
                    break;
                }
                let cut = r.ellipsize(line, w, FontRole::Caption);
                r.text(
                    &cut,
                    Rect::new(x, y, w, line_h),
                    FontRole::Caption,
                    if live { theme::TEXT_DIM } else { theme::TEXT_MUTED },
                    Align::Left,
                );
                y += line_h;
            }
        }

        self.button(
            r,
            Rect::new(x, open_y, m.px(108), m.px(24)),
            "Open servers",
            ButtonKind::Ghost,
            FontRole::CaptionSemibold,
            Action::Nav(Screen::Servers),
        );
    }

    /// Quick-play carousel: saved servers as tiles, two per page when they fit,
    /// with prev/next and a one-click join. Page 0 keeps the old quick-join row.
    fn paint_servers_card(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        let pad = m.px(16);
        self.paint_card(r, rect);
        let x = rect.x + pad;
        let w = (rect.w - pad * 2).max(0);
        let mut y = rect.y + pad;

        let eyebrow_h = m.px(16);
        self.paint_eyebrow(
            r,
            Rect::new(x, y, w / 2, eyebrow_h),
            "QUICK PLAY",
            nav_asset(Screen::Servers),
        );
        let len = self.servers.len();
        let arrow = m.px(20);
        let next = Rect::new(x + w - arrow, y, arrow, eyebrow_h);
        let prev = Rect::new(next.x - arrow - m.px(4), y, arrow, eyebrow_h);
        if len == 0 {
            let count = "0 saved".to_string();
            let cw = r.text_width(&count, FontRole::Caption);
            r.text(
                &count,
                Rect::new(x + w - cw, y, cw + m.px(2), eyebrow_h),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Right,
            );
        } else {
            self.button(r, prev, "<", ButtonKind::Ghost, FontRole::CaptionSemibold, Action::CarouselPrev);
            self.button(r, next, ">", ButtonKind::Ghost, FontRole::CaptionSemibold, Action::CarouselNext);
        }
        y += eyebrow_h + m.px(5);

        let manage_y = rect.bottom() - pad - m.px(24);
        let entries: Vec<(usize, ServerEntry)> = self
            .servers
            .iter()
            .cloned()
            .enumerate()
            .collect();
        if entries.is_empty() {
            r.text(
                "No servers saved yet.",
                Rect::new(x, y, w, m.px(20)),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Left,
            );
        } else {
            let visible = if w >= m.px(220) { CAROUSEL_PAGE } else { 1 };
            self.carousel_visible = visible;
            let first = self.home_carousel.min(entries.len() - 1) / visible * visible;
            self.home_carousel = first;
            let gap = m.px(8);
            let tile_w = (w - gap * (visible as i32 - 1)) / visible as i32;
            let tile_h = (manage_y - m.px(8) - y).max(0);
            let can_play = self.can_play();
            for slot in 0..visible {
                let index = first + slot;
                let Some((index, entry)) = entries.get(index) else { break };
                let tile = Rect::new(x + slot as i32 * (tile_w + gap), y, tile_w, tile_h);
                if tile.h < m.px(44) {
                    break;
                }
                let tile_action = Action::QuickPlayTile(*index);
                let (hovered, pressed) = self.button_state(&tile_action);
                let bg = r.interactive_fill(
                    theme::RAISED,
                    theme::HOVER,
                    theme::HOVER,
                    hovered,
                    pressed,
                );
                r.round_rect(tile, m.px(theme::RADIUS_SM), bg, Some(theme::BORDER));
                self.register(tile, tile_action);

                let join_h = m.px(22);
                let join = Rect::new(
                    tile.x + m.px(6),
                    tile.bottom() - m.px(6) - join_h,
                    (tile.w - m.px(12)).max(0),
                    join_h,
                );
                let text_w = (tile.w - m.px(20)).max(0);
                let name = r.ellipsize(&entry.name, text_w, FontRole::BodySemibold);
                r.text(
                    &name,
                    Rect::new(tile.x + m.px(10), tile.y + m.px(8), text_w, m.px(16)),
                    FontRole::BodySemibold,
                    theme::TEXT,
                    Align::Left,
                );
                let address = r.ellipsize(&entry.address_label(), text_w, FontRole::Caption);
                r.text(
                    &address,
                    Rect::new(tile.x + m.px(10), tile.y + m.px(24), text_w, m.px(14)),
                    FontRole::Caption,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
                if join.y - m.px(16) > tile.y + m.px(38) {
                    let status = r.ellipsize(
                        &self.ping_cache.state(entry).label(),
                        text_w,
                        FontRole::Micro,
                    );
                    r.text(
                        &status,
                        Rect::new(tile.x + m.px(10), tile.y + m.px(38), text_w, m.px(12)),
                        FontRole::Micro,
                        theme::TEXT_MUTED,
                        Align::Left,
                    );
                }
                if can_play {
                    self.button(
                        r,
                        join,
                        "Join",
                        ButtonKind::Secondary,
                        FontRole::CaptionSemibold,
                        Action::JoinServer(*index),
                    );
                } else {
                    self.paint_disabled_button(r, join, "Join", FontRole::CaptionSemibold);
                }
            }
        }
        let manage = Rect::new(x, manage_y, m.px(84), m.px(24));
        self.button(
            r,
            manage,
            "Manage",
            ButtonKind::Ghost,
            FontRole::CaptionSemibold,
            Action::Nav(Screen::Servers),
        );
    }

    /// Secondary card: Lunar profiles with a direct "Use" action.
    fn paint_profiles_card(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        let pad = m.px(16);
        self.paint_card(r, rect);
        let x = rect.x + pad;
        let w = (rect.w - pad * 2).max(0);
        let mut y = rect.y + pad;

        let eyebrow_h = m.px(16);
        self.paint_eyebrow(
            r,
            Rect::new(x, y, w / 2, eyebrow_h),
            "PROFILES",
            nav_asset(Screen::Profiles),
        );
        let count = format!("{} found", self.profiles.len());
        let cw = r.text_width(&count, FontRole::Caption);
        r.text(
            &count,
            Rect::new(x + w - cw, y, cw + m.px(2), eyebrow_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Right,
        );
        y += eyebrow_h + m.px(5);

        let current = self.config.profile_name.clone();
        let entries: Vec<(usize, String, String, bool, bool)> = self
            .profiles
            .iter()
            .enumerate()
            .take(2)
            .map(|(i, p)| {
                (
                    i,
                    p.entry.display_name.clone(),
                    p.entry.status_label(),
                    p.entry.active,
                    current == p.entry.name,
                )
            })
            .collect();
        let row_h = m.px(32);
        if entries.is_empty() {
            r.text(
                "No Lunar profiles found.",
                Rect::new(x, y, w, m.px(20)),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Left,
            );
        } else {
            for (i, name, status, active, in_use) in entries {
                if y + row_h > rect.bottom() - pad {
                    break;
                }
                let row = Rect::new(x, y, w, row_h - m.px(3));
                let use_w = m.px(50);
                let use_rect = Rect::new(
                    row.right() - use_w,
                    row.y + (row.h - m.px(22)) / 2,
                    use_w,
                    m.px(22),
                );
                let dot = if active {
                    theme::SUCCESS
                } else if in_use {
                    theme::ACCENT
                } else {
                    theme::TEXT_MUTED
                };
                r.fill_circle(row.x + m.px(4), row.y + row.h / 2, m.px(3), dot);
                let tx = row.x + m.px(14);
                let tx_w = (use_rect.x - m.px(8) - tx).max(0);
                r.text(
                    &name,
                    Rect::new(tx, row.y, tx_w, row.h / 2),
                    FontRole::BodySemibold,
                    if in_use { theme::TEXT } else { theme::TEXT_DIM },
                    Align::Left,
                );
                r.text(
                    &status,
                    Rect::new(tx, row.y + row.h / 2, tx_w, row.h / 2),
                    FontRole::Caption,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
                self.register(row, Action::Nav(Screen::Profiles));
                self.button(
                    r,
                    use_rect,
                    "Use",
                    if in_use {
                        ButtonKind::Secondary
                    } else {
                        ButtonKind::Primary
                    },
                    FontRole::CaptionSemibold,
                    Action::UseProfile(i),
                );
                y += row_h;
            }
        }
        let manage = Rect::new(x, rect.bottom() - pad - m.px(24), m.px(84), m.px(24));
        self.button(
            r,
            manage,
            "Manage",
            ButtonKind::Ghost,
            FontRole::CaptionSemibold,
            Action::Nav(Screen::Profiles),
        );
    }

    /// Footer status line: state, live message, clock, progress and the read-only sources.
    fn paint_home_footer(&mut self, r: &mut Renderer, l: &Layout, rect: Rect) {
        let m = l.m;
        let pad = m.px(16);
        self.paint_card(r, rect);
        let x = rect.x + pad;
        let w = (rect.w - pad * 2).max(0);
        let mut y = rect.y + m.px(12);
        let row_h = m.px(20);

        let tone = self.status_tone;
        let title = self.status_title;
        let message = self.status.clone();
        let clock = self.session_clock_text();
        let dot_r = m.px(4);
        r.fill_circle(x + dot_r, y + row_h / 2, dot_r, tone_color(tone));
        let title_x = x + dot_r * 2 + m.px(10);
        let title_w = r.text_width(title, FontRole::BodySemibold);
        r.text(
            title,
            Rect::new(title_x, y, title_w + m.px(4), row_h),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        let clock_w = m.px(84);
        let clock_x = rect.right() - pad - clock_w;
        r.text(
            &clock,
            Rect::new(clock_x, y, clock_w, row_h),
            FontRole::Mono,
            theme::TEXT_MUTED,
            Align::Right,
        );
        let msg_x = title_x + title_w + m.px(10);
        r.text(
            &message,
            Rect::new(msg_x, y, (clock_x - m.px(10) - msg_x).max(0), row_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        y += row_h + m.px(6);

        if self.launch_is_busy() {
            let bar = Rect::new(x, y + m.px(2), w, m.px(6));
            let radius = bar.h / 2;
            r.fill_round_rect(bar, radius, theme::RAISED);
            let determinate = match &self.launch {
                LaunchState::Preparing {
                    progress: Some((done, total)),
                    ..
                } if *total > 0 => Some((*done, *total)),
                _ => None,
            };
            if let Some((done, total)) = determinate {
                let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
                let fill_w = ((w as f32) * frac).round() as i32;
                if fill_w > 0 {
                    r.fill_round_rect(
                        Rect::new(x, bar.y, fill_w.max(bar.h), bar.h),
                        radius,
                        theme::ACCENT,
                    );
                }
            } else {
                let seg_w = (w * 30 / 100).max(bar.h * 2).min(w.max(0));
                let phase = (self.pulse % 64) as i32;
                let tri = if phase < 32 { phase } else { 64 - phase };
                let bx = x + (w - seg_w).max(0) * tri / 32;
                r.fill_round_rect(Rect::new(bx, bar.y, seg_w, bar.h), radius, theme::ACCENT);
            }
            y += m.px(12);
            let caption = self.progress_caption();
            let last = self.last_line.clone().unwrap_or_default();
            let text = if last.is_empty() {
                caption
            } else {
                format!("{caption}  ·  {last}")
            };
            r.text(
                &text,
                Rect::new(x, y, w, m.px(14)),
                FontRole::Caption,
                theme::TEXT_DIM,
                Align::Left,
            );
        } else {
            let last = self
                .last_line
                .clone()
                .unwrap_or_else(|| "No launch output yet.".to_string());
            r.text(
                &last,
                Rect::new(x, y, w, m.px(16)),
                FontRole::Mono,
                theme::TEXT_MUTED,
                Align::Left,
            );
        }

        // Bottom micro line: Lunar defaults plus our config path, ellipsized.
        let bottom = Rect::new(x, rect.bottom() - pad - m.px(12), w, m.px(12));
        let lunar = lunar_summary(self.lunar_found, &self.lunar_defaults, &self.paths.lunar_settings);
        let line = format!("{lunar}  ·  Config: {}", self.paths.own.display());
        let cut = r.ellipsize(&line, bottom.w, FontRole::Micro);
        r.text(&cut, bottom, FontRole::Micro, theme::TEXT_MUTED, Align::Left);
    }

    /// Failure card shown in the secondary-card slot (Copy info / Open logs / Retry).
    fn paint_failure_card(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        let pad = m.px(16);
        self.paint_card(r, rect);
        if rect.h < m.px(92) {
            return;
        }
        let (stage, message, tail_last) = match &self.launch {
            LaunchState::Failed {
                stage,
                message,
                tail,
            } => (*stage, message.clone(), tail.last().cloned()),
            _ => return,
        };
        let x = rect.x + pad;
        let w = (rect.w - pad * 2).max(0);
        let mut y = rect.y + m.px(12);
        r.text(
            &format!("LAUNCH FAILED  ·  {}", stage.label().to_uppercase()),
            Rect::new(x, y, w, m.px(14)),
            FontRole::CaptionSemibold,
            theme::DANGER,
            Align::Left,
        );
        y += m.px(14) + m.px(4);
        let msg_h = m.px(32);
        r.text_block(&message, Rect::new(x, y, w, msg_h), FontRole::Body, theme::TEXT);
        y += msg_h + m.px(2);
        if let Some(last) = tail_last {
            r.text(
                &last,
                Rect::new(x, y, w, m.px(14)),
                FontRole::Mono,
                theme::TEXT_MUTED,
                Align::Left,
            );
            y += m.px(16);
        }
        let btn_h = m.px(28);
        if y + btn_h <= rect.bottom() - m.px(8) {
            let mut bx = x;
            for (label, action, kind) in [
                ("Copy info", Action::CopyInfo, ButtonKind::Secondary),
                ("Open logs", Action::OpenLogsFolder, ButtonKind::Secondary),
                ("Retry", Action::Play, ButtonKind::Primary),
            ] {
                let bw = r.text_width(label, FontRole::CaptionSemibold) + m.px(22);
                self.button(
                    r,
                    Rect::new(bx, y, bw, btn_h),
                    label,
                    kind,
                    FontRole::CaptionSemibold,
                    action,
                );
                bx += bw + m.px(6);
            }
        }
    }

    fn paint_logs(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let inner = l.inner;
        let mut y = self.paint_screen_header(r, l, "Logs", Screen::Logs.subtitle());

        // Toolbar: source chips and regex mode on the left, log actions on the right.
        let chip_h = m.px(30);
        let mut cx = inner.x;
        for filter in [LogFilter::All, LogFilter::Launcher, LogFilter::Game] {
            let label = filter.label();
            let active = self.log_filter == filter;
            let w = m.px(28) + r.text_width(label, FontRole::BodySemibold);
            let rect = Rect::new(cx, y, w, chip_h);
            self.chip_button(r, rect, label, active, Action::LogFilter(filter));
            cx = rect.right() + m.px(8);
        }
        let regex_on = self.config.log_regex;
        let regex_w = m.px(26) + r.text_width("Regex", FontRole::BodySemibold);
        let regex = Rect::new(cx, y, regex_w, chip_h);
        self.chip_button(r, regex, "Regex", regex_on, Action::ToggleLogRegex);
        cx = regex.right() + m.px(8);

        let relaunch_w = self.button_width(r, "Relaunch");
        let relaunch = Rect::new(inner.right() - relaunch_w, y, relaunch_w, chip_h);
        let copy_w = self.button_width(r, "Copy");
        let copy = Rect::new(relaunch.x - m.px(8) - copy_w, y, copy_w, chip_h);
        let open_w = self.button_width(r, "Open in Explorer");
        let open = Rect::new(copy.x - m.px(8) - open_w, y, open_w, chip_h);
        self.button(
            r,
            open,
            "Open in Explorer",
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::OpenLogsFolder,
        );
        self.button(
            r,
            copy,
            "Copy",
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::CopyLogs,
        );
        if self.can_play() {
            self.button(
                r,
                relaunch,
                "Relaunch",
                ButtonKind::Primary,
                FontRole::BodySemibold,
                Action::RelaunchLaunch,
            );
        } else {
            self.paint_disabled_button(r, relaunch, "Relaunch", FontRole::BodySemibold);
        }
        // Count caption between the chips and the action row, when it fits.
        let counts = format!(
            "{} shown · {} kept (cap {})",
            self.filtered_logs().len(),
            self.logs.len(),
            LOG_CAP
        );
        let counts_x = cx + m.px(12);
        let counts_w = (open.x - m.px(12) - counts_x).max(0);
        if counts_w > m.px(120) {
            r.text(
                &counts,
                Rect::new(counts_x, y, counts_w, chip_h),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Left,
            );
        }
        y += chip_h + m.px(8);

        // Search row over the live buffer (substring, or the regex dialect when enabled).
        let clear_w = if self.config.log_search.is_empty() {
            0
        } else {
            m.px(64)
        };
        let search_gap = if clear_w > 0 { m.px(8) } else { 0 };
        let search = Rect::new(
            inner.x,
            y,
            (inner.w - clear_w - search_gap).max(0),
            m.px(30),
        );
        self.paint_input_field(
            r,
            search,
            Field::LogSearch,
            "Search logs (substring, or regex when enabled)…",
            FontRole::Mono,
        );
        if clear_w > 0 {
            self.button(
                r,
                Rect::new(search.right() + search_gap, y, clear_w, m.px(30)),
                "Clear",
                ButtonKind::Secondary,
                FontRole::CaptionSemibold,
                Action::ClearLogSearch,
            );
        }
        y += m.px(30) + m.px(10);

        // Dark log surface, bottom-aligned so the newest line is always visible.
        let log_rect = Rect::new(inner.x, y, inner.w, (inner.bottom() - y).max(0));
        if log_rect.h < m.px(40) {
            return;
        }
        r.round_rect(
            log_rect,
            m.px(theme::RADIUS_CARD),
            theme::LOG_BG,
            Some(theme::BORDER),
        );
        let line_h = m.px(18);
        let text_pad = m.px(12);
        let viewport = log_rect.inset(text_pad, text_pad);
        let rows = (viewport.h / line_h).max(0) as usize;
        if rows == 0 || viewport.w <= 0 {
            return;
        }
        let entries = self.filtered_logs();
        let saved = r.push_clip(viewport);
        let mut ly = viewport.y;
        if entries.is_empty() {
            let hint = if self.logs.is_empty() {
                "No log lines yet. Press Play on Home to start a launch."
            } else if self.config.log_search.trim().is_empty() {
                "No lines match this filter."
            } else {
                "No lines match the filter and search."
            };
            r.text(
                hint,
                Rect::new(viewport.x, ly, viewport.w, line_h),
                FontRole::Mono,
                theme::TEXT_MUTED,
                Align::Left,
            );
        } else {
            let start = entries.len().saturating_sub(rows);
            for entry in &entries[start..] {
                let color = match entry.kind {
                    LogKind::Launcher => theme::LOG_FG,
                    LogKind::GameOut => theme::TEXT_DIM,
                    LogKind::GameErr => theme::DANGER,
                };
                r.text(
                    &entry.text,
                    Rect::new(viewport.x, ly, viewport.w, line_h),
                    FontRole::Mono,
                    color,
                    Align::Left,
                );
                ly += line_h;
            }
        }
        r.pop_clip(saved);
    }

    fn paint_input_field(
        &mut self,
        r: &mut Renderer,
        rect: Rect,
        field: Field,
        placeholder: &str,
        role: FontRole,
    ) {
        let m = r.metrics();
        let focused = self.focus == Some(field);
        let radius = m.px(theme::RADIUS_SMALL);
        r.round_rect(
            rect,
            radius,
            theme::BG,
            Some(if focused { theme::ACCENT } else { theme::BORDER }),
        );
        let pad = m.px(10);
        let inner = Rect::new(rect.x + pad, rect.y, (rect.w - pad * 2).max(0), rect.h);
        let text = self.field_text(field).to_string();
        if text.is_empty() {
            r.text(placeholder, inner, role, theme::TEXT_MUTED, Align::Left);
        } else {
            r.text(&text, inner, role, theme::TEXT, Align::Left);
        }
        if focused {
            let tw = r.text_width(&text, role).min(inner.w);
            let cx = (inner.x + tw + m.px(2)).min(rect.right() - m.px(4));
            let caret_h = m.px(16);
            r.fill_rect(
                Rect::new(cx, rect.y + (rect.h - caret_h) / 2, m.px(1).max(1), caret_h),
                theme::TEXT,
            );
        }
        self.register(rect, Action::FocusField(field));
    }

    fn paint_labeled_input(
        &mut self,
        r: &mut Renderer,
        x: i32,
        y: i32,
        w: i32,
        label: &str,
        field: Field,
        placeholder: &str,
    ) -> i32 {
        let m = r.metrics();
        r.text(
            label,
            Rect::new(x, y, w, m.px(16)),
            FontRole::Caption,
            theme::TEXT_DIM,
            Align::Left,
        );
        let rect = Rect::new(x, y + m.px(18), w, m.px(30));
        self.paint_input_field(r, rect, field, placeholder, FontRole::Body);
        rect.bottom()
    }

    fn paint_version_menu(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        // Dismiss layer under the menu rows: any click outside a row closes the dropdown.
        self.register(Rect::new(0, 0, l.w, l.h), Action::DismissVersionMenu);
        let Some(anchor) = self.version_chip_rect else {
            return;
        };
        let items = self.versions.clone();
        if items.is_empty() {
            return;
        }
        let pad = m.px(6);
        let item_h = m.px(32);
        let installed = self.installed_versions.clone();
        let text_w = items
            .iter()
            .map(|v| r.text_width(v, FontRole::BodySemibold))
            .max()
            .unwrap_or(0);
        let suffix_w = r.text_width(" (not installed)", FontRole::Caption);
        let menu_w = anchor
            .w
            .max(text_w + suffix_w + pad * 2 + m.px(26))
            .min(m.px(260));
        let menu_h = pad * 2 + item_h * items.len() as i32;
        let x = anchor
            .x
            .clamp(m.px(8), (l.w - menu_w - m.px(8)).max(m.px(8)));
        let mut y = anchor.bottom() + m.px(4);
        if y + menu_h > l.h - m.px(8) {
            y = (anchor.y - menu_h - m.px(4)).max(m.px(8));
        }
        let menu = Rect::new(x, y, menu_w, menu_h);
        let radius = m.px(theme::RADIUS_BUTTON);
        r.round_rect(menu, radius, theme::RAISED, Some(theme::BORDER));
        let mut iy = menu.y + pad;
        for (i, version) in items.iter().enumerate() {
            let row = Rect::new(menu.x + m.px(4), iy, menu.w - m.px(8), item_h);
            let current = *version == self.config.version_id;
            let action = Action::SelectVersion(i);
            let (hovered, pressed) = self.button_state(&action);
            let is_installed = installed.iter().any(|v| v == version);
            if current || hovered || pressed {
                let bg = if pressed {
                    theme::RAISED
                } else if hovered {
                    theme::HOVER
                } else {
                    theme::RAISED
                };
                r.fill_round_rect(row, m.px(6), bg);
            }
            let tx = row.x + m.px(10);
            let tw = r.text_width(version, FontRole::BodySemibold);
            r.text(
                version,
                Rect::new(tx, row.y, tw + m.px(4), row.h),
                FontRole::BodySemibold,
                if current { theme::ACCENT } else { theme::TEXT },
                Align::Left,
            );
            if !is_installed {
                r.text(
                    " (not installed)",
                    Rect::new(
                        tx + tw + m.px(2),
                        row.y,
                        (row.w - (tx - row.x) - tw - m.px(4)).max(0),
                        row.h,
                    ),
                    FontRole::Caption,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
            } else if current {
                let cx = row.right() - m.px(14);
                let cy = row.y + row.h / 2;
                let a = m.px(5);
                r.line(cx - a, cy, cx - m.px(1), cy + m.px(4), theme::ACCENT);
                r.line(cx - m.px(1), cy + m.px(4), cx + a, cy - m.px(4), theme::ACCENT);
            }
            self.register(row, action);
            iy += item_h;
        }
    }

    /// Dropdown from the Home profile chip; rows reuse [`Action::UseProfile`] so the chip and
    /// the Profiles tab commit through one path.
    fn paint_profile_menu(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        self.register(Rect::new(0, 0, l.w, l.h), Action::DismissProfileMenu);
        let Some(anchor) = self.profile_chip_rect else {
            return;
        };
        let items = self.profiles.clone();
        let pad = m.px(6);
        let item_h = m.px(34);
        let rows = items.len().max(1);
        let text_w = items
            .iter()
            .map(|p| r.text_width(&p.entry.display_name, FontRole::BodySemibold))
            .max()
            .unwrap_or(0);
        let menu_w = anchor
            .w
            .max(text_w + m.px(96))
            .min(m.px(320));
        let menu_h = pad * 2 + item_h * rows as i32;
        let x = anchor
            .x
            .clamp(m.px(8), (l.w - menu_w - m.px(8)).max(m.px(8)));
        let mut y = anchor.bottom() + m.px(4);
        if y + menu_h > l.h - m.px(8) {
            y = (anchor.y - menu_h - m.px(4)).max(m.px(8));
        }
        let menu = Rect::new(x, y, menu_w, menu_h);
        r.round_rect(
            menu,
            m.px(theme::RADIUS_BUTTON),
            theme::RAISED,
            Some(theme::BORDER),
        );

        if items.is_empty() {
            let row = Rect::new(menu.x + m.px(4), menu.y + pad, menu.w - m.px(8), item_h);
            r.text(
                "Manage profiles",
                Rect::new(row.x + m.px(10), row.y, row.w - m.px(20), row.h),
                FontRole::Body,
                theme::TEXT_DIM,
                Align::Left,
            );
            self.register(row, Action::Nav(Screen::Profiles));
            return;
        }

        let icon_slugs: Vec<String> = items.iter().map(|p| p.entry.icon_name.clone()).collect();
        let mut iy = menu.y + pad;
        for (i, profile) in items.iter().enumerate() {
            let row = Rect::new(menu.x + m.px(4), iy, menu.w - m.px(8), item_h);
            let current = profile.entry.name == self.config.profile_name;
            let action = Action::UseProfile(i);
            let (hovered, pressed) = self.button_state(&action);
            if current || hovered || pressed {
                r.fill_round_rect(
                    row,
                    m.px(6),
                    if pressed {
                        theme::PANEL
                    } else if hovered {
                        theme::HOVER
                    } else {
                        theme::PANEL
                    },
                );
            }
            let dot_x = row.x + m.px(12);
            let dot_y = row.y + row.h / 2;
            let icon = lunar_assets::ui().profile_icon(&icon_slugs[i]);
            let drew = icon
                .map(|img| {
                    let s = m.px(16);
                    r.draw_rgba_tinted(
                        img,
                        Rect::new(dot_x - s / 2, dot_y - s / 2, s, s),
                        RgbaFit::Contain,
                        if current { theme::ACCENT } else { theme::TEXT_DIM },
                        255,
                    )
                })
                .unwrap_or(false);
            if !drew {
                r.fill_circle(
                    dot_x,
                    dot_y,
                    m.px(3),
                    if current { theme::ACCENT } else { theme::TEXT_MUTED },
                );
            }
            let tx = dot_x + m.px(12);
            let status = profile.entry.status_label();
            let status_w = r.text_width(&status, FontRole::Micro);
            r.text(
                &profile.entry.display_name,
                Rect::new(tx, row.y, (row.right() - m.px(10) - status_w - tx).max(0), row.h),
                FontRole::BodySemibold,
                if current { theme::ACCENT } else { theme::TEXT },
                Align::Left,
            );
            r.text(
                &status,
                Rect::new(row.right() - m.px(8) - status_w, row.y, status_w + m.px(2), row.h),
                FontRole::Micro,
                theme::TEXT_MUTED,
                Align::Right,
            );
            self.register(row, action);
            iy += item_h;
        }
    }

    fn paint_profiles(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let inner = l.inner;
        let y = self.paint_screen_header(r, l, "Profiles", Screen::Profiles.subtitle());
        let gap = m.px(12);
        let body_h = (inner.bottom() - y).max(0);
        if body_h < m.px(80) {
            return;
        }
        let list_w = m.px(280).min(inner.w - m.px(240)).max(m.px(200));
        let list = Rect::new(inner.x, y, list_w, body_h);
        let detail = Rect::new(list.right() + gap, y, (inner.w - list_w - gap).max(0), body_h);
        let pad = m.px(14);
        let eyebrow_h = m.px(16);

        // ---- list card ----------------------------------------------------
        self.paint_card(r, list);
        let lx = list.x + pad;
        let lw = list.w - pad * 2;
        let mut ly = list.y + pad;
        self.paint_eyebrow(
            r,
            Rect::new(lx, ly, lw, eyebrow_h),
            "LUNAR PROFILES",
            nav_asset(Screen::Profiles),
        );
        let count = format!("{} profile(s)", self.profiles.len());
        let cw = r.text_width(&count, FontRole::Caption);
        r.text(
            &count,
            Rect::new(lx + lw - cw - m.px(2), ly, cw + m.px(4), eyebrow_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Right,
        );
        ly += eyebrow_h + m.px(4);
        r.text(
            "profile_manager.json · create, duplicate, rename, delete",
            Rect::new(lx, ly, lw, m.px(16)),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
        ly += m.px(20);

        let btn_h = m.px(30);
        let footer_h = btn_h + m.px(6) + m.px(30);
        let footer_y = list.bottom() - pad - footer_h;
        let rows_bottom = (footer_y - m.px(8)).max(ly);
        if let Some(err) = self.profiles_error.clone() {
            r.text_block(
                &err,
                Rect::new(lx, ly, lw, (rows_bottom - ly).max(0)),
                FontRole::Caption,
                theme::TEXT_MUTED,
            );
        }
        let rows_area = Rect::new(lx, ly, lw, (rows_bottom - ly).max(0));
        let saved_clip = r.push_clip(rows_area);
        let row_h = m.px(46);
        let mut ry = rows_area.y;
        let entries: Vec<(usize, String, String, bool, bool, bool)> = self
            .profiles
            .iter()
            .enumerate()
            .map(|(i, p)| {
                (
                    i,
                    p.entry.display_name.clone(),
                    p.entry.status_label(),
                    p.entry.active,
                    p.entry.default,
                    self.config.profile_name == p.entry.name,
                )
            })
            .collect();
        for (i, name, status, active, default, in_use) in entries {
            if ry + row_h > rows_area.bottom() {
                break;
            }
            let row = Rect::new(rows_area.x, ry, rows_area.w, row_h - m.px(4));
            let selected = self.selected_profile == Some(i);
            let action = Action::SelectProfile(i);
            let (hovered, pressed) = self.button_state(&action);
            if selected || hovered || pressed {
                let bg = if selected {
                    theme::RAISED
                } else if pressed {
                    theme::RAISED
                } else {
                    theme::HOVER
                };
                r.fill_round_rect(row, m.px(6), bg);
            }
            if selected {
                r.fill_round_rect(
                    Rect::new(row.x, row.y + m.px(6), m.px(3), row.h - m.px(12)),
                    m.px(2),
                    theme::ACCENT,
                );
            }
            let dot_color = if active {
                theme::SUCCESS
            } else if default {
                theme::ACCENT
            } else {
                theme::TEXT_MUTED
            };
            let dot_x = row.x + m.px(15);
            let dot_y = row.y + row.h / 2;
            let icon_slug = self
                .profiles
                .get(i)
                .map(|p| p.entry.icon_name.clone())
                .unwrap_or_default();
            let mut tx = dot_x + m.px(14);
            if let Some(img) = lunar_assets::ui().profile_icon(&icon_slug) {
                let s = m.px(16);
                if r.draw_rgba_tinted(
                    img,
                    Rect::new(dot_x - s / 2, dot_y - s / 2, s, s),
                    RgbaFit::Contain,
                    theme::TEXT,
                    255,
                ) {
                    tx = dot_x + s / 2 + m.px(10);
                }
            } else {
                r.fill_circle(dot_x, dot_y, m.px(4), dot_color);
            }
            let tw = (row.right() - tx - m.px(8)).max(0);
            r.text(
                &name,
                Rect::new(tx, row.y + m.px(4), tw, m.px(20)),
                FontRole::BodySemibold,
                if selected { theme::TEXT } else { theme::TEXT_DIM },
                Align::Left,
            );
            let sub = if in_use {
                format!("{status} · in launcher")
            } else {
                status
            };
            r.text(
                &sub,
                Rect::new(tx, row.y + m.px(24), tw, m.px(14)),
                FontRole::Caption,
                if active {
                    theme::SUCCESS
                } else {
                    theme::TEXT_MUTED
                },
                Align::Left,
            );
            self.register(row, action);
            ry += row_h;
        }
        r.pop_clip(saved_clip);

        let reload_label = "Reload";
        let gap = m.px(8);
        let bw = ((lw - gap * 2) / 3).max(m.px(1));
        let reload_rect = Rect::new(lx, footer_y, bw, btn_h);
        self.button(
            r,
            reload_rect,
            reload_label,
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::ReloadProfiles,
        );
        let new_rect = Rect::new(reload_rect.right() + gap, footer_y, bw, btn_h);
        self.button(
            r,
            new_rect,
            "+ New",
            ButtonKind::Primary,
            FontRole::BodySemibold,
            Action::CreateProfile,
        );
        let import_rect = Rect::new(new_rect.right() + gap, footer_y, bw, btn_h);
        self.button(
            r,
            import_rect,
            "Import",
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::PreviewLunarImport,
        );
        r.text(
            "Writes go through ProfileStore: atomic save, .ojbs.bak kept.",
            Rect::new(lx, footer_y + btn_h + m.px(6), lw, m.px(14)),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
        let (hint, hint_tone) = match &self.profiles_notice {
            Some((tone, message)) => (message.clone(), tone_color(*tone)),
            None => (
                "Use in launcher sets launcher.json profileName.".to_string(),
                theme::TEXT_MUTED,
            ),
        };
        r.text(
            &hint,
            Rect::new(lx, footer_y + btn_h + m.px(20), lw, m.px(14)),
            FontRole::Caption,
            hint_tone,
            Align::Left,
        );

        // ---- detail card --------------------------------------------------
        if self.lunar_import_preview.is_some() {
            self.paint_lunar_import_panel(r, detail);
            return;
        }
        self.paint_card(r, detail);
        let dx = detail.x + pad;
        let dw = (detail.w - pad * 2).max(0);
        let mut dy = detail.y + pad;
        let Some(index) = self.selected_profile.filter(|i| *i < self.profiles.len()) else {
            r.text(
                "NO PROFILE SELECTED",
                Rect::new(dx, dy, dw, eyebrow_h),
                FontRole::CaptionSemibold,
                theme::ACCENT,
                Align::Left,
            );
            dy += eyebrow_h + m.px(10);
            let msg = if self.profiles.is_empty() {
                "No Lunar profiles found. Open Lunar Client once so it writes profile_manager.json, then press Reload."
            } else {
                "Select a profile on the left to see its summary."
            };
            r.text_block(
                msg,
                Rect::new(dx, dy, dw, m.px(64)),
                FontRole::Body,
                theme::TEXT_DIM,
            );
            return;
        };
        let summary = self.profiles[index].clone();
        let entry = summary.entry.clone();
        let btn_h = m.px(32);
        let open_label = "Open folder";
        let ow = r.text_width(open_label, FontRole::BodySemibold) + m.px(24);
        let use_label = "Use in launcher";
        let uw = r.text_width(use_label, FontRole::BodySemibold) + m.px(24);
        let open_rect = Rect::new(dx + dw - ow, dy, ow, btn_h);
        let use_rect = Rect::new(open_rect.x - m.px(8) - uw, dy, uw, btn_h);
        let title_w = (use_rect.x - m.px(12) - dx).max(m.px(40));
        let in_launcher = self.config.profile_name == entry.name;
        let mut title_x = dx;
        if let Some(img) = lunar_assets::ui().profile_icon(&entry.icon_name) {
            let s = m.px(24);
            if r.draw_rgba_tinted(
                img,
                Rect::new(dx, dy + (btn_h - s) / 2, s, s),
                RgbaFit::Contain,
                theme::TEXT,
                255,
            ) {
                title_x = dx + s + m.px(10);
            }
        }
        r.text(
            &entry.display_name,
            Rect::new(title_x, dy, (title_w - (title_x - dx)).max(0), btn_h),
            FontRole::Heading,
            theme::TEXT,
            Align::Left,
        );
        self.button(
            r,
            use_rect,
            use_label,
            if in_launcher {
                ButtonKind::Secondary
            } else {
                ButtonKind::Primary
            },
            FontRole::BodySemibold,
            Action::UseProfile(index),
        );
        self.button(
            r,
            open_rect,
            open_label,
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::OpenProfileFolder(index),
        );
        dy += btn_h + m.px(8);

        // Profile management row: the built-in Default profile keeps Rename/Delete disabled.
        let protected = self
            .profile_store
            .as_ref()
            .map_or(false, |store| store.is_protected(index));
        let can_delete = !protected && self.profiles.len() > 1;
        let manage_h = m.px(30);
        let dup_rect = Rect::new(dx, dy, m.px(92), manage_h);
        self.button(
            r,
            dup_rect,
            "Duplicate",
            ButtonKind::Secondary,
            FontRole::CaptionSemibold,
            Action::DuplicateProfile(index),
        );
        let rename_label = if self.renaming_profile == Some(index) {
            "Save name"
        } else {
            "Rename"
        };
        let rename_rect = Rect::new(dup_rect.right() + m.px(8), dy, m.px(92), manage_h);
        if protected {
            self.paint_disabled_button(r, rename_rect, rename_label, FontRole::CaptionSemibold);
        } else {
            self.button(
                r,
                rename_rect,
                rename_label,
                if self.renaming_profile == Some(index) {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                FontRole::CaptionSemibold,
                Action::RenameProfile(index),
            );
        }
        let delete_rect = Rect::new(rename_rect.right() + m.px(8), dy, m.px(84), manage_h);
        if can_delete {
            self.button(
                r,
                delete_rect,
                "Delete",
                ButtonKind::Secondary,
                FontRole::CaptionSemibold,
                Action::DeleteProfile(index),
            );
        } else {
            self.paint_disabled_button(r, delete_rect, "Delete", FontRole::CaptionSemibold);
        }
        dy += manage_h + m.px(8);
        if self.renaming_profile == Some(index) {
            let input_w = dw.min(m.px(360));
            let bottom = self.paint_labeled_input(
                r,
                dx,
                dy,
                input_w,
                "Profile name (Enter saves, Esc cancels)",
                Field::ProfileName,
                entry.display_name.as_str(),
            );
            dy = bottom + m.px(8);
        }

        let icon = if entry.icon_name.is_empty() {
            "(none)"
        } else {
            entry.icon_name.as_str()
        };
        let server = if entry.server.is_empty() {
            "(none)"
        } else {
            entry.server.as_str()
        };
        let status_line = format!(
            "{}  ·  icon: {icon}  ·  server: {server}{}",
            entry.status_label(),
            if in_launcher { "  ·  in use by launcher" } else { "" }
        );
        r.text(
            &status_line,
            Rect::new(dx, dy, dw, m.px(18)),
            FontRole::Caption,
            if in_launcher {
                theme::SUCCESS
            } else {
                theme::TEXT_DIM
            },
            Align::Left,
        );
        dy += m.px(19);
        r.text(
            &summary.folder.display().to_string(),
            Rect::new(dx, dy, dw, m.px(18)),
            FontRole::Mono,
            theme::TEXT_MUTED,
            Align::Left,
        );
        dy += m.px(24);

        // Icon picker: keeps the profile's bound server, only swaps the icon slug.
        r.text(
            "Icon",
            Rect::new(dx, dy, m.px(36), m.px(24)),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
        let mut ix = dx + m.px(36);
        for (label, slug) in [
            ("none", ""),
            ("sword", "crossed-swords"),
            ("apple", "apple"),
            ("gem", "diamond"),
            ("heart", "heart"),
        ] {
            let w = r.text_width(label, FontRole::CaptionSemibold) + m.px(16);
            let rect = Rect::new(ix, dy, w, m.px(24));
            let active = entry.icon_name == slug;
            self.chip_button(
                r,
                rect,
                label,
                active,
                Action::SetProfileIcon(index, slug.to_string(), entry.server.clone()),
            );
            ix += w + m.px(6);
        }
        dy += m.px(30);

        // Per-profile launch override: on = the profile's stored options win over global.
        let override_options = self.selected_profile_override().cloned();
        let override_active = override_options.is_some();
        let toggle_label = if override_active {
            "Use profile: on"
        } else {
            "Use profile: off"
        };
        let toggle_w = r.text_width(toggle_label, FontRole::BodySemibold) + m.px(24);
        let toggle_rect = Rect::new(dx, dy, toggle_w, m.px(28));
        self.chip_button(
            r,
            toggle_rect,
            toggle_label,
            override_active,
            Action::ToggleProfileOptions,
        );
        let summary_text = match &override_options {
            Some(options) => {
                let resolved = launch_options::resolve_launch_options(
                    &self.config,
                    Some(options),
                    self.lunar_defaults.allocated_memory_mb,
                );
                format!("Profile launch options: {}", resolved.summary())
            }
            None => "Profile launch options: inherit the global settings.".to_string(),
        };
        let mut after_toggle = toggle_rect.right() + m.px(10);
        if override_active {
            let edit_label = if self.profile_options_editor { "Done" } else { "Edit" };
            let edit_w = r.text_width(edit_label, FontRole::CaptionSemibold) + m.px(20);
            let edit_rect = Rect::new(after_toggle, dy, edit_w, m.px(28));
            self.chip_button(
                r,
                edit_rect,
                edit_label,
                self.profile_options_editor,
                Action::ToggleProfileOptionsEditor,
            );
            after_toggle = edit_rect.right() + m.px(10);
        }
        r.text(
            &summary_text,
            Rect::new(
                after_toggle,
                dy,
                (dw - (after_toggle - dx)).max(0),
                m.px(28),
            ),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
        dy += m.px(34);

        let box_h = m.px(148);
        let summary_box = Rect::new(dx, dy, dw, box_h.min((detail.bottom() - pad - dy).max(0)));
        if self.profile_options_editor && override_active {
            self.paint_profile_override_editor(r, summary_box);
        } else {
            r.round_rect(summary_box, m.px(theme::RADIUS_SMALL), theme::RAISED, Some(theme::BORDER_SOFT));
            let bx = summary_box.x + m.px(14);
            let bw = (summary_box.w - m.px(28)).max(0);
            let mut by = summary_box.y + m.px(12);
            let line_h = m.px(24);
            let rows = [
                format!(
                    "Mods enabled: {} / {}  (from mods.json)",
                    summary.mods_enabled, summary.mods_total
                ),
                format!(
                    "Override files: {}  (mods\\*.json with settings beyond the header)",
                    summary.mod_overrides
                ),
                format!(
                    "General: {} keys{}",
                    summary.general_keys,
                    if summary.has_general {
                        ""
                    } else {
                        " (general.json missing)"
                    }
                ),
                format!("Controls: {} bindings", summary.control_bindings),
                format!("Performance: {} keys", summary.performance_keys),
            ];
            for (i, line) in rows.iter().enumerate() {
                if by + line_h > summary_box.bottom() {
                    break;
                }
                r.text(
                    line,
                    Rect::new(bx, by, bw, line_h),
                    if i == 0 {
                        FontRole::BodySemibold
                    } else {
                        FontRole::Body
                    },
                    if i == 0 { theme::TEXT } else { theme::TEXT_DIM },
                    Align::Left,
                );
                by += line_h;
            }
        }
        dy = summary_box.bottom() + m.px(10);
        r.text(
            &format!(
                "Game version: {}  (set on Home / Settings → Version)",
                self.config.version_id
            ),
            Rect::new(dx, dy, dw, m.px(18)),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        dy += m.px(22);

        // Inline setting editor for the four files ProfileStore accepts. Hidden when the
        // card is too short rather than drawn over the footer.
        let editor_h = m.px(18) + m.px(28) + m.px(50) + m.px(8);
        if dy + editor_h <= detail.bottom() - pad {
            r.text(
                "EDIT PROFILE FILE",
                Rect::new(dx, dy, dw, m.px(16)),
                FontRole::CaptionSemibold,
                theme::ACCENT,
                Align::Left,
            );
            dy += m.px(18);
            let mut fx = dx;
            let file_index = self
                .profile_setting_file
                .min(profiles::PROFILE_SETTING_FILES.len() - 1);
            for (i, file) in profiles::PROFILE_SETTING_FILES.iter().enumerate() {
                let label = file.trim_end_matches(".json");
                let w = r.text_width(label, FontRole::CaptionSemibold) + m.px(16);
                let rect = Rect::new(fx, dy, w, m.px(24));
                self.chip_button(
                    r,
                    rect,
                    label,
                    file_index == i,
                    Action::SelectProfileSettingFile(i),
                );
                fx += w + m.px(6);
            }
            dy += m.px(28);
            let value_w = m.px(120);
            let key_w = ((dw - value_w - m.px(8) - m.px(92) - m.px(16)) / 2).max(m.px(80));
            let key_bottom = self.paint_labeled_input(
                r,
                dx,
                dy,
                key_w,
                "Key",
                Field::ProfileSettingKey,
                "e.g. FPS.enabled",
            );
            let value_bottom = self.paint_labeled_input(
                r,
                dx + key_w + m.px(8),
                dy,
                value_w,
                "JSON value",
                Field::ProfileSettingValue,
                "true",
            );
            let value_text = self.profile_setting_value.clone();
            let value = serde_json::from_str(&value_text)
                .unwrap_or(serde_json::Value::String(value_text));
            let set_rect = Rect::new(
                dx + key_w + value_w + m.px(16),
                dy + m.px(18),
                dw - key_w - value_w - m.px(16),
                m.px(30),
            );
            self.button(
                r,
                set_rect,
                "Set value",
                ButtonKind::Primary,
                FontRole::CaptionSemibold,
                Action::EditProfileSetting(
                    index,
                    profiles::PROFILE_SETTING_FILES[file_index].to_string(),
                    self.profile_setting_key.clone(),
                    value,
                ),
            );
            dy = key_bottom.max(value_bottom) + m.px(8);
        }

        if dy + m.px(18) <= detail.bottom() - pad + m.px(4) {
            r.text(
                "Metadata for now: Lunar's mods/controls stay untouched and are not consumed by the Rust client yet.",
                Rect::new(dx, dy, dw, m.px(18)),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Left,
            );
        }
    }

    /// Import from Lunar panel (replaces the profile detail card while open): editable
    /// source root, source/destination paths, one row per previewed profile and the
    /// Confirm/Cancel footer.
    fn paint_lunar_import_panel(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        let pad = m.px(14);
        self.paint_card(r, rect);
        let x = rect.x + pad;
        let w = (rect.w - pad * 2).max(0);
        let mut y = rect.y + pad;
        let eyebrow_h = m.px(16);
        let preview = self.lunar_import_preview.clone().unwrap_or_default();
        let dest_root = self
            .profile_store
            .as_ref()
            .map(|store| store.game_dir().to_path_buf())
            .unwrap_or_else(|| profiles::game_settings_dir(&self.paths.lunar_dir));

        self.paint_eyebrow(
            r,
            Rect::new(x, y, w, eyebrow_h),
            "IMPORT FROM LUNAR",
            nav_asset(Screen::Profiles),
        );
        y += eyebrow_h + m.px(6);

        let summary = preview.summary();
        let summary_color = if preview.error.is_some() {
            theme::DANGER
        } else if preview.importable() > 0 {
            theme::SUCCESS
        } else {
            theme::TEXT_MUTED
        };
        r.text(
            &summary,
            Rect::new(x, y, w, m.px(16)),
            FontRole::Caption,
            summary_color,
            Align::Left,
        );
        y += m.px(20);

        // Source root: editable path plus a Preview button that re-plans.
        let preview_w = m.px(74);
        let input_w = (w - preview_w - m.px(8)).max(m.px(80));
        self.paint_input_field(
            r,
            Rect::new(x, y, input_w, m.px(30)),
            Field::LunarImportSource,
            "Source Lunar folder",
            FontRole::Mono,
        );
        self.button(
            r,
            Rect::new(x + input_w + m.px(8), y, (w - input_w - m.px(8)).max(0), m.px(30)),
            "Preview",
            ButtonKind::Secondary,
            FontRole::CaptionSemibold,
            Action::PreviewLunarImport,
        );
        y += m.px(30) + m.px(8);

        let source_root = if preview.source.as_os_str().is_empty() {
            "(not scanned yet)".to_string()
        } else {
            preview.source.display().to_string()
        };
        for line in [
            format!("Source: {source_root}"),
            format!("Destination: {}", dest_root.display()),
        ] {
            let cut = r.ellipsize(&line, w, FontRole::Micro);
            r.text(
                &cut,
                Rect::new(x, y, w, m.px(12)),
                FontRole::Micro,
                theme::TEXT_MUTED,
                Align::Left,
            );
            y += m.px(13);
        }
        y += m.px(4);

        let footer_h = m.px(32);
        let footer_y = rect.bottom() - pad - footer_h;
        let rows = Rect::new(x, y, w, (footer_y - m.px(8) - y).max(0));
        if rows.h > m.px(20) {
            let saved = r.push_clip(rows);
            let row_h = m.px(48);
            let mut visible = (rows.h / row_h).max(0) as usize;
            if preview.items.len() > visible && visible > 0 {
                visible -= 1; // reserve the "more" caption line
            }
            let more = preview.items.len().saturating_sub(visible);
            if preview.items.is_empty() {
                r.text(
                    "No Lunar profiles found at the source folder.",
                    Rect::new(rows.x, rows.y, rows.w, m.px(16)),
                    FontRole::Caption,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
            }
            for (i, item) in preview.items.iter().take(visible).enumerate() {
                let row = Rect::new(rows.x, rows.y + i as i32 * row_h, rows.w, row_h - m.px(4));
                r.round_rect(row, m.px(6), theme::RAISED, Some(theme::BORDER_SOFT));
                let badge = item.action.label();
                let badge_color = match item.action {
                    LunarImportAction::Create => theme::SUCCESS,
                    LunarImportAction::Update => theme::ACCENT,
                    LunarImportAction::Skip => theme::TEXT_MUTED,
                };
                let badge_w = r.text_width(badge, FontRole::Micro);
                r.text(
                    badge,
                    Rect::new(
                        row.right() - m.px(8) - badge_w,
                        row.y + m.px(4),
                        badge_w + m.px(2),
                        m.px(14),
                    ),
                    FontRole::Micro,
                    badge_color,
                    Align::Right,
                );
                let text_x = row.x + m.px(8);
                let text_w = (row.right() - m.px(8) - badge_w - m.px(10) - text_x).max(0);
                let title = if item.source_name == item.display_name {
                    item.display_name.clone()
                } else {
                    format!("{}  ({})", item.display_name, item.source_name)
                };
                r.text(
                    &title,
                    Rect::new(text_x, row.y + m.px(3), text_w, m.px(16)),
                    FontRole::BodySemibold,
                    if item.action == LunarImportAction::Skip {
                        theme::TEXT_DIM
                    } else {
                        theme::TEXT
                    },
                    Align::Left,
                );
                let target = if item.target_name.is_empty() {
                    "skipped".to_string()
                } else {
                    format!("→ {}", item.target_name)
                };
                r.text(
                    &format!("{target} · {}", item.detail()),
                    Rect::new(text_x, row.y + m.px(19), text_w, m.px(12)),
                    FontRole::Caption,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
                if !item.note.is_empty() {
                    let note = r.ellipsize(&item.note, text_w, FontRole::Caption);
                    r.text(
                        &note,
                        Rect::new(text_x, row.y + m.px(32), text_w, m.px(12)),
                        FontRole::Caption,
                        theme::WARNING,
                        Align::Left,
                    );
                }
            }
            if more > 0 {
                r.text(
                    &format!(
                        "… {more} more profile(s) not shown; the import still covers all of them."
                    ),
                    Rect::new(rows.x, rows.y + visible as i32 * row_h, rows.w, m.px(14)),
                    FontRole::Caption,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
            }
            r.pop_clip(saved);
        }

        let can_import = preview.error.is_none() && preview.importable() > 0;
        let confirm = Rect::new(x, footer_y, m.px(118), footer_h);
        if can_import {
            self.button(
                r,
                confirm,
                "Confirm import",
                ButtonKind::Primary,
                FontRole::CaptionSemibold,
                Action::ConfirmLunarImport,
            );
        } else {
            self.paint_disabled_button(r, confirm, "Confirm import", FontRole::CaptionSemibold);
        }
        let cancel = Rect::new(confirm.right() + m.px(8), footer_y, m.px(84), footer_h);
        self.button(
            r,
            cancel,
            "Cancel",
            ButtonKind::Secondary,
            FontRole::CaptionSemibold,
            Action::CancelLunarImport,
        );
    }

    /// Inline editor for the selected profile's launch override (shown in the summary box
    /// while `profile_options_editor` is on).
    fn paint_profile_override_editor(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        r.round_rect(
            rect,
            m.px(theme::RADIUS_SMALL),
            theme::RAISED,
            Some(theme::ACCENT),
        );
        if rect.h < m.px(110) {
            return;
        }
        let bx = rect.x + m.px(14);
        let bw = (rect.w - m.px(28)).max(0);
        let mut by = rect.y + m.px(10);
        let row_h = m.px(28);
        let options = self.selected_profile_override().cloned().unwrap_or_default();

        // Row 1: heap stepper + fullscreen toggle.
        r.text(
            "Heap",
            Rect::new(bx, by, m.px(48), row_h),
            FontRole::Caption,
            theme::TEXT_DIM,
            Align::Left,
        );
        let memory = options.memory_mb.unwrap_or_else(|| self.effective_memory_mb());
        let step_w = m.px(24);
        let value_w = m.px(56);
        let minus = Rect::new(
            bx + m.px(52),
            by + (row_h - step_w) / 2,
            step_w,
            step_w,
        );
        let value = Rect::new(minus.right() + m.px(4), by, value_w, row_h);
        let plus = Rect::new(
            value.right() + m.px(4),
            by + (row_h - step_w) / 2,
            step_w,
            step_w,
        );
        self.stepper_button(r, minus, "-", Action::ProfileMemoryDown, true);
        r.text(
            &format!("{memory}m"),
            value,
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Center,
        );
        self.stepper_button(r, plus, "+", Action::ProfileMemoryUp, true);
        let fullscreen = options.fullscreen.unwrap_or(false);
        let fs_label = if fullscreen { "Fullscreen" } else { "Windowed" };
        let fs_w = r.text_width(fs_label, FontRole::CaptionSemibold) + m.px(20);
        let fs_rect = Rect::new(rect.right() - m.px(14) - fs_w, by, fs_w, row_h);
        self.chip_button(
            r,
            fs_rect,
            fs_label,
            fullscreen,
            Action::ToggleProfileFullscreen,
        );
        by += row_h;

        // Row 2: window width / height steppers.
        r.text(
            "Window",
            Rect::new(bx, by, m.px(48), row_h),
            FontRole::Caption,
            theme::TEXT_DIM,
            Align::Left,
        );
        let width = options.width.unwrap_or(self.config.resolution.width);
        let height = options.height.unwrap_or(self.config.resolution.height);
        let half = (bw - m.px(52) - m.px(8)) / 2;
        self.paint_stepper(
            r,
            Rect::new(bx + m.px(52), by, half, row_h),
            &if width == 0 { "auto".to_string() } else { width.to_string() },
            Action::ProfileWidthDown,
            Action::ProfileWidthUp,
            true,
            true,
            m.px(40),
        );
        self.paint_stepper(
            r,
            Rect::new(bx + m.px(52) + half + m.px(8), by, half, row_h),
            &if height == 0 { "auto".to_string() } else { height.to_string() },
            Action::ProfileHeightDown,
            Action::ProfileHeightUp,
            true,
            true,
            m.px(40),
        );
        by += row_h;

        // Row 3: extra JVM args (Enter or leaving the field commits).
        r.text(
            "Extra args",
            Rect::new(bx, by, m.px(70), row_h),
            FontRole::Caption,
            theme::TEXT_DIM,
            Align::Left,
        );
        let input = Rect::new(bx + m.px(72), by, (bw - m.px(72)).max(0), row_h);
        self.paint_input_field(
            r,
            input,
            Field::ProfileExtraJvmArgs,
            field_placeholder(Field::ProfileExtraJvmArgs),
            FontRole::Mono,
        );
    }

    fn paint_servers(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let inner = l.inner;
        let y = self.paint_screen_header(r, l, "Servers", Screen::Servers.subtitle());
        let gap = m.px(12);
        let body_h = (inner.bottom() - y).max(0);
        if body_h < m.px(80) {
            return;
        }
        let list_w = m.px(388).min(inner.w - m.px(260)).max(m.px(240));
        let list = Rect::new(inner.x, y, list_w, body_h);
        let detail = Rect::new(list.right() + gap, y, (inner.w - list_w - gap).max(0), body_h);
        let pad = m.px(14);
        let eyebrow_h = m.px(16);

        // ---- list card ----------------------------------------------------
        self.paint_card(r, list);
        let lx = list.x + pad;
        let lw = list.w - pad * 2;
        let mut ly = list.y + pad;
        self.paint_eyebrow(
            r,
            Rect::new(lx, ly, lw, eyebrow_h),
            "SAVED SERVERS",
            nav_asset(Screen::Servers),
        );
        let count = format!("{} server(s)", self.servers.len());
        let cw = r.text_width(&count, FontRole::Caption);
        r.text(
            &count,
            Rect::new(lx + lw - cw - m.px(2), ly, cw + m.px(4), eyebrow_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Right,
        );
        ly += eyebrow_h + m.px(8);

        // Search + sort cycle.
        let bar_h = m.px(30);
        let sort_w = m.px(102);
        let search_w = (lw - sort_w - m.px(8)).max(0);
        self.paint_input_field(
            r,
            Rect::new(lx, ly, search_w, bar_h),
            Field::ServerSearch,
            "Search servers",
            FontRole::Body,
        );
        let sort_label = format!("Sort: {}", self.server_sort.label());
        self.button(
            r,
            Rect::new(lx + search_w + m.px(8), ly, sort_w, bar_h),
            &sort_label,
            ButtonKind::Secondary,
            FontRole::CaptionSemibold,
            Action::CycleServerSort,
        );
        ly += bar_h + m.px(8);

        let btn_h = m.px(30);
        let footer_h = btn_h + m.px(8) + m.px(16) + m.px(16);
        let footer_y = list.bottom() - pad - footer_h;
        let rows_bottom = (footer_y - m.px(8)).max(ly);
        let rows_area = Rect::new(lx, ly, lw, (rows_bottom - ly).max(0));
        let saved_clip = r.push_clip(rows_area);
        let row_h = m.px(86);
        let can_play = self.can_play();

        // Filtered + sorted view of the saved list (indices stay in saved-space).
        let order = servers::filter_sort_servers(
            &self.servers,
            &self.server_search,
            self.server_sort,
            |entry| self.ping_cache.state(entry),
        );
        let visible = (rows_area.h / row_h).max(1) as usize;
        self.server_scroll_max = order.len().saturating_sub(visible);
        self.server_scroll = self.server_scroll.min(self.server_scroll_max);
        self.server_row_rects.clear();
        let rows: Vec<ServerRowView> = order
            .iter()
            .skip(self.server_scroll)
            .take(visible)
            .map(|&index| {
                let entry = &self.servers[index];
                let state = self.ping_cache.state(entry);
                let status = state.status().cloned();
                ServerRowView {
                    index,
                    name: entry.name.clone(),
                    address: entry.address_label(),
                    note: entry.note.clone().unwrap_or_default(),
                    state,
                    status,
                    last_ping: self.ping_cache.last_ping(entry),
                    favicon_key: entry.address_label().to_ascii_lowercase(),
                }
            })
            .collect();

        if order.is_empty() {
            let message = if self.servers.is_empty() {
                "No servers saved yet. Fill the form on the right and press Add server."
            } else {
                "No server matches the search."
            };
            r.text_block(
                message,
                Rect::new(rows_area.x, rows_area.y, rows_area.w, m.px(40)),
                FontRole::Caption,
                theme::TEXT_MUTED,
            );
        }

        for (slot, row) in rows.iter().enumerate() {
            let rect = Rect::new(
                rows_area.x,
                rows_area.y + slot as i32 * row_h,
                rows_area.w,
                row_h - m.px(4),
            );
            self.server_row_rects.push((row.index, rect));
            let selected = self.selected_server == Some(row.index);
            let row_action = Action::SelectServer(row.index);
            let (hovered, pressed) = self.button_state(&row_action);
            if selected || hovered || pressed {
                let bg = if selected {
                    theme::RAISED
                } else if pressed {
                    theme::RAISED
                } else {
                    theme::HOVER
                };
                r.fill_round_rect(rect, m.px(6), bg);
            }
            self.register(rect, row_action);

            // 32x32 favicon from the status response, placeholder otherwise.
            let icon = Rect::new(rect.x + m.px(10), rect.y + m.px(10), m.px(32), m.px(32));
            let favicon = if let Some(status) = &row.status {
                match self.favicon_cache.get(&row.favicon_key).cloned() {
                    Some(cached) => cached,
                    None => {
                        let decoded = servers::favicon_image(status.favicon.as_deref());
                        self.favicon_cache
                            .insert(row.favicon_key.clone(), decoded.clone());
                        decoded
                    }
                }
            } else {
                None
            };
            match &favicon {
                Some(image) => {
                    r.draw_rgba(image, icon, RgbaFit::Contain);
                }
                None => self.paint_server_placeholder_icon(r, icon),
            }

            let text_x = icon.right() + m.px(10);
            let text_w = (rect.right() - m.px(10) - text_x).max(0);
            let ping_w = m.px(44);
            let ping_rect = Rect::new(
                rect.right() - m.px(10) - ping_w,
                rect.y + m.px(6),
                ping_w,
                m.px(20),
            );
            r.text(
                &row.name,
                Rect::new(
                    text_x,
                    rect.y + m.px(5),
                    (text_w - ping_w - m.px(6)).max(0),
                    m.px(16),
                ),
                FontRole::BodySemibold,
                theme::TEXT,
                Align::Left,
            );

            match &row.state {
                PingState::Online(status) => {
                    self.paint_motd(
                        r,
                        &status.motd_raw,
                        Rect::new(text_x, rect.y + m.px(23), text_w, m.px(28)),
                    );
                    let meta_y = rect.y + m.px(53);
                    r.text(
                        &status.players_label(),
                        Rect::new(text_x, meta_y, m.px(58), m.px(13)),
                        FontRole::Caption,
                        theme::TEXT_DIM,
                        Align::Left,
                    );
                    r.text(
                        &status.version_name,
                        Rect::new(text_x + m.px(60), meta_y, m.px(62), m.px(13)),
                        FontRole::Caption,
                        theme::TEXT_MUTED,
                        Align::Left,
                    );
                    if let Some(at) = row.last_ping {
                        r.text(
                            &servers::ago_label(at.elapsed().as_secs()),
                            Rect::new(text_x + m.px(124), meta_y, m.px(64), m.px(13)),
                            FontRole::Caption,
                            theme::TEXT_MUTED,
                            Align::Left,
                        );
                    }
                    let ms = status.latency_label();
                    let ms_w = r.text_width(&ms, FontRole::Caption);
                    let bars_w = m.px(30);
                    let bars_x = rect.right() - m.px(10) - bars_w;
                    r.text(
                        &ms,
                        Rect::new(bars_x - m.px(4) - ms_w, meta_y, ms_w + m.px(2), m.px(13)),
                        FontRole::Caption,
                        theme::TEXT_MUTED,
                        Align::Right,
                    );
                    let bars = servers::latency_bars(status.latency_ms);
                    self.paint_latency_bars(
                        r,
                        Rect::new(bars_x, meta_y + m.px(2), bars_w, m.px(10)),
                        bars,
                        latency_color(bars),
                    );
                }
                PingState::Pinging => {
                    let dots = ".".repeat(self.pulse as usize % 3 + 1);
                    r.text(
                        &row.address,
                        Rect::new(text_x, rect.y + m.px(23), text_w, m.px(13)),
                        FontRole::Caption,
                        theme::TEXT_DIM,
                        Align::Left,
                    );
                    r.text(
                        &format!("Pinging{dots}"),
                        Rect::new(text_x, rect.y + m.px(38), text_w, m.px(13)),
                        FontRole::Caption,
                        theme::ACCENT,
                        Align::Left,
                    );
                }
                PingState::Offline(error) => {
                    r.text(
                        "Offline",
                        Rect::new(text_x, rect.y + m.px(23), text_w, m.px(13)),
                        FontRole::Caption,
                        theme::DANGER,
                        Align::Left,
                    );
                    let line = r.ellipsize(error, text_w, FontRole::Caption);
                    r.text(
                        &line,
                        Rect::new(text_x, rect.y + m.px(38), text_w, m.px(13)),
                        FontRole::Caption,
                        theme::TEXT_MUTED,
                        Align::Left,
                    );
                    r.text(
                        &row.address,
                        Rect::new(text_x, rect.y + m.px(53), text_w, m.px(13)),
                        FontRole::Caption,
                        theme::TEXT_MUTED,
                        Align::Left,
                    );
                }
                PingState::Idle => {
                    r.text(
                        &row.address,
                        Rect::new(text_x, rect.y + m.px(23), text_w, m.px(13)),
                        FontRole::Caption,
                        theme::TEXT_DIM,
                        Align::Left,
                    );
                    if !row.note.is_empty() {
                        let line = r.ellipsize(&row.note, text_w, FontRole::Caption);
                        r.text(
                            &line,
                            Rect::new(text_x, rect.y + m.px(38), text_w, m.px(13)),
                            FontRole::Caption,
                            theme::TEXT_MUTED,
                            Align::Left,
                        );
                    }
                    r.text(
                        "Not pinged",
                        Rect::new(text_x, rect.y + m.px(53), text_w, m.px(13)),
                        FontRole::Caption,
                        theme::TEXT_MUTED,
                        Align::Left,
                    );
                }
            }

            if row.state.is_pinging() {
                self.paint_disabled_button(r, ping_rect, "…", FontRole::CaptionSemibold);
            } else {
                self.button(
                    r,
                    ping_rect,
                    "Ping",
                    ButtonKind::Ghost,
                    FontRole::CaptionSemibold,
                    Action::PingServer(row.index),
                );
            }
        }
        r.pop_clip(saved_clip);


        let new_rect = Rect::new(lx, footer_y, m.px(64), btn_h);
        self.button(
            r,
            new_rect,
            "+ New",
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::NewServer,
        );
        let rm_rect = Rect::new(new_rect.right() + m.px(8), footer_y, m.px(72), btn_h);
        if self.selected_server.is_some() {
            self.button(
                r,
                rm_rect,
                "Remove",
                ButtonKind::Secondary,
                FontRole::BodySemibold,
                Action::RemoveServer,
            );
        } else {
            self.paint_disabled_button(r, rm_rect, "Remove", FontRole::BodySemibold);
        }
        let join_rect = Rect::new(rm_rect.right() + m.px(8), footer_y, m.px(56), btn_h);
        match self.selected_server.filter(|index| *index < self.servers.len()) {
            Some(index) if can_play => self.button(
                r,
                join_rect,
                "Join",
                ButtonKind::Primary,
                FontRole::BodySemibold,
                Action::JoinServer(index),
            ),
            _ => self.paint_disabled_button(r, join_rect, "Join", FontRole::BodySemibold),
        }
        let ping_all_rect = Rect::new(join_rect.right() + m.px(8), footer_y, m.px(76), btn_h);
        self.button(
            r,
            ping_all_rect,
            "Ping all",
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::RefreshServerPings,
        );
        let path_text = format!("Stored in {}", self.servers_path().display());
        r.text(
            &path_text,
            Rect::new(lx, footer_y + btn_h + m.px(8), lw, m.px(16)),
            FontRole::Mono,
            theme::TEXT_MUTED,
            Align::Left,
        );
        let (hint, hint_tone) = match &self.servers_notice {
            Some((tone, message)) => (message.clone(), tone_color(*tone)),
            None => (
                "Click a row to edit; Join launches with --server/--port. Right-click (or the Apps key) opens the row menu.".to_string(),
                theme::TEXT_MUTED,
            ),
        };
        r.text(
            &hint,
            Rect::new(lx, footer_y + btn_h + m.px(24), lw, m.px(16)),
            FontRole::Caption,
            hint_tone,
            Align::Left,
        );

        // ---- detail / form card -------------------------------------------
        self.paint_card(r, detail);
        let dx = detail.x + pad;
        let dw = (detail.w - pad * 2).max(0);
        let mut dy = detail.y + pad;
        let title = match self.selected_server {
            Some(i) if i < self.servers.len() => format!("EDIT SERVER  ·  {}", self.servers[i].name),
            _ => "ADD SERVER".to_string(),
        };
        r.text(
            &title,
            Rect::new(dx, dy, dw, eyebrow_h),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );
        dy += eyebrow_h + m.px(10);

        let b = self.paint_labeled_input(
            r,
            dx,
            dy,
            dw,
            "Name (optional — defaults to the address)",
            Field::ServerName,
            "Hypixel",
        );
        dy = b + m.px(8);
        let port_w = m.px(112);
        let addr_w = (dw - port_w - m.px(10)).max(m.px(80));
        let b1 = self.paint_labeled_input(
            r,
            dx,
            dy,
            addr_w,
            "Address (required)",
            Field::ServerAddress,
            "mc.hypixel.net",
        );
        let b2 = self.paint_labeled_input(
            r,
            dx + addr_w + m.px(10),
            dy,
            port_w,
            "Port (optional)",
            Field::ServerPort,
            "25565",
        );
        dy = b1.max(b2) + m.px(8);
        let b = self.paint_labeled_input(
            r,
            dx,
            dy,
            dw,
            "Note (optional)",
            Field::ServerNote,
            "Hypixel Network",
        );
        dy = b + m.px(12);

        let save_label = if self.selected_server.is_some() {
            "Save changes"
        } else {
            "Add server"
        };
        let save_rect = Rect::new(dx, dy, m.px(124), m.px(32));
        self.button(
            r,
            save_rect,
            save_label,
            ButtonKind::Primary,
            FontRole::BodySemibold,
            Action::SaveServer,
        );
        let clear_rect = Rect::new(save_rect.right() + m.px(8), dy, m.px(104), m.px(32));
        self.button(
            r,
            clear_rect,
            "Clear form",
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::NewServer,
        );
        dy = save_rect.bottom() + m.px(12);

        if let Some(err) = self.servers_error.clone() {
            let h = r.text_block(
                &err,
                Rect::new(dx, dy, dw, (detail.bottom() - pad - dy).min(m.px(44)).max(0)),
                FontRole::Caption,
                theme::DANGER,
            );
            dy += h + m.px(6);
        }
        let hint = "Join appends quickplay args to Minecraft 1.8.9 Main: --server <address> --port <port> (blank port = 25565). The game still needs to be installed in .minecraft; Play/Join validate the version manifest.";
        if dy + m.px(16) <= detail.bottom() - pad {
            r.text_block(
                hint,
                Rect::new(dx, dy, dw, (detail.bottom() - pad - dy).max(0)),
                FontRole::Caption,
                theme::TEXT_MUTED,
            );
        }

        self.paint_server_menu(r, l);
    }

    /// MOTD block with per-segment colours, wrapped to two lines by character budget.
    fn paint_motd(&mut self, r: &mut Renderer, raw: &str, rect: Rect) -> i32 {
        let m = r.metrics();
        let line_h = m.px(13);
        let char_w = r.text_width("M", FontRole::Caption).max(1);
        let max_chars = (rect.w / char_w).max(1) as usize;
        let lines = servers::motd_lines(raw, max_chars);
        let visible = (rect.h / line_h).max(0) as usize;
        for (line_index, line) in lines.iter().take(visible).enumerate() {
            let mut x = rect.x;
            for segment in line {
                if segment.text.is_empty() || x >= rect.right() {
                    continue;
                }
                let role = if segment.style.bold {
                    FontRole::CaptionSemibold
                } else {
                    FontRole::Caption
                };
                let width = r.text_width(&segment.text, role);
                let (red, green, blue) = segment.style.color.rgb();
                r.text(
                    &segment.text,
                    Rect::new(x, rect.y + line_index as i32 * line_h, (rect.right() - x).min(width + m.px(2)), line_h),
                    role,
                    theme::rgb(red, green, blue),
                    Align::Left,
                );
                x += width;
            }
        }
        lines.len() as i32 * line_h
    }

    /// Five ascending bars, the first `filled` in `color`.
    fn paint_latency_bars(&mut self, r: &mut Renderer, rect: Rect, filled: u8, color: COLORREF) {
        let gap = (rect.w / 20).max(1);
        let bar_w = ((rect.w - gap * 4) / 5).max(1);
        for step in 0..5i32 {
            let percent = 35 + step * 65 / 4;
            let h = (rect.h * percent / 100).max(1);
            let bar = Rect::new(
                rect.x + step * (bar_w + gap),
                rect.bottom() - h,
                bar_w,
                h,
            );
            r.fill_rect(
                bar,
                if (step as u8) < filled {
                    color
                } else {
                    theme::BORDER
                },
            );
        }
    }

    /// Vector globe shown when a status has no decodable favicon.
    fn paint_server_placeholder_icon(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        r.fill_round_rect(rect, m.px(4), theme::RAISED);
        let cx = rect.x + rect.w / 2;
        let cy = rect.y + rect.h / 2;
        let radius = (rect.w.min(rect.h) / 2 - m.px(5)).max(2);
        r.stroke_circle(cx, cy, radius, theme::TEXT_MUTED, m.px(1).max(1));
        r.line(cx - radius, cy, cx + radius, cy, theme::TEXT_MUTED);
        r.line(cx, cy - radius, cx, cy + radius, theme::TEXT_MUTED);
    }

    /// Row context menu (Join / Edit / Remove / Refresh) over the list.
    fn paint_server_menu(&mut self, r: &mut Renderer, l: &Layout) {
        let Some(menu) = self.server_menu else {
            return;
        };
        if menu.index >= self.servers.len() {
            self.server_menu = None;
            return;
        }
        let m = l.m;
        // Dismiss layer under the items: any click outside the menu closes it.
        self.register(Rect::new(0, 0, l.w, l.h), Action::CloseServerMenu);
        let items: [(&str, Action, COLORREF); 4] = [
            ("Join", Action::ServerMenuJoin(menu.index), theme::TEXT),
            ("Edit", Action::ServerMenuEdit(menu.index), theme::TEXT),
            ("Remove", Action::ServerMenuRemove(menu.index), theme::DANGER),
            ("Refresh", Action::ServerMenuRefresh(menu.index), theme::TEXT),
        ];
        let pad = m.px(6);
        let item_h = m.px(28);
        let menu_w = m.px(140);
        let menu_h = pad * 2 + item_h * items.len() as i32;
        let x = menu.x.clamp(m.px(8), (l.w - menu_w - m.px(8)).max(m.px(8)));
        let y = menu.y.clamp(m.px(8), (l.h - menu_h - m.px(8)).max(m.px(8)));
        let rect = Rect::new(x, y, menu_w, menu_h);
        r.round_rect(
            rect,
            m.px(theme::RADIUS_BUTTON),
            theme::RAISED,
            Some(theme::BORDER),
        );
        let mut iy = rect.y + pad;
        for (label, action, color) in items {
            let row = Rect::new(rect.x + m.px(4), iy, rect.w - m.px(8), item_h);
            let (hovered, pressed) = self.button_state(&action);
            if hovered || pressed {
                r.fill_round_rect(
                    row,
                    m.px(4),
                    if pressed { theme::RAISED } else { theme::HOVER },
                );
            }
            r.text(
                label,
                Rect::new(row.x + m.px(8), row.y, row.w - m.px(16), row.h),
                FontRole::Body,
                color,
                Align::Left,
            );
            self.register(row, action);
            iy += item_h;
        }
    }

    fn paint_accounts_drawer(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let drawer_w = m.px(DRAWER_W).min(l.w);
        let top = l.top_bar.bottom();
        let drawer = Rect::new(l.w - drawer_w, top, drawer_w, (l.h - top).max(0));
        if drawer.h <= 0 {
            return;
        }
        // Dismiss region: content/rail left of the drawer (top bar stays live for the chip).
        self.register(Rect::new(0, top, drawer.x, drawer.h), Action::DrawerDismiss);
        r.fill_rect(drawer, theme::PANEL);
        r.line(drawer.x, drawer.y, drawer.x, drawer.bottom(), theme::BORDER);

        let saved = r.push_clip(drawer);
        let pad = m.px(16);
        let x = drawer.x + pad;
        let cw = (drawer.w - pad * 2).max(0);
        let mut y = drawer.y + pad;

        // Header.
        let header_h = m.px(30);
        let mut header_x = x;
        if let Some(icon) = &lunar_assets::ui().account_icon {
            let s = m.px(22);
            if r.draw_rgba(
                icon,
                Rect::new(x, y + (header_h - s) / 2, s, s),
                RgbaFit::Contain,
            ) {
                header_x = x + s + m.px(8);
            }
        }
        r.text(
            "Accounts",
            Rect::new(header_x, y, (drawer.right() - pad - m.px(36) - header_x).max(0), header_h),
            FontRole::Heading,
            theme::TEXT,
            Align::Left,
        );
        let close = Rect::new(drawer.right() - pad - m.px(28), y + m.px(1), m.px(28), m.px(28));
        self.button(
            r,
            close,
            "x",
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::CloseDrawer,
        );
        y += header_h + m.px(4);

        // Sources + next refresh deadline.
        r.text(
            "Merged from the ojbs store and Lunar accounts.json:",
            Rect::new(x, y, cw, m.px(16)),
            FontRole::Caption,
            theme::TEXT_DIM,
            Align::Left,
        );
        y += m.px(17);
        let store_text = format!(
            "ojbs  {}",
            self.account_manager_paths().store.display()
        );
        r.text(
            &store_text,
            Rect::new(x, y, cw, m.px(16)),
            FontRole::Mono,
            theme::TEXT_MUTED,
            Align::Left,
        );
        y += m.px(17);
        let lunar_text = format!("lunar {}", self.accounts_path().display());
        r.text(
            &lunar_text,
            Rect::new(x, y, cw, m.px(16)),
            FontRole::Mono,
            theme::TEXT_MUTED,
            Align::Left,
        );
        y += m.px(17);
        let now = worker::unix_secs_now();
        let deadline = format!("Next refresh: {}", self.refresh_deadline_text(now));
        r.text(
            &deadline,
            Rect::new(x, y, cw, m.px(16)),
            FontRole::Caption,
            if self.accounts_deadline.is_some() {
                theme::ACCENT
            } else {
                theme::TEXT_MUTED
            },
            Align::Left,
        );
        y += m.px(16) + m.px(8);
        r.line(x, y, x + cw, y, theme::BORDER);
        y += m.px(8);

        // Bottom-anchored geometry.
        let footer_h = m.px(122);
        let footer_y = drawer.bottom() - pad - footer_h;
        let offline_h = m.px(128);
        let offline_y = footer_y - m.px(8) - offline_h;
        if offline_y > y {
            r.line(x, offline_y, x + cw, offline_y, theme::BORDER);
        }
        let list_bottom = (offline_y - m.px(8)).max(y);
        let rows_area = Rect::new(x, y, cw, (list_bottom - y).max(0));

        // ---- account rows --------------------------------------------------
        let saved_list = r.push_clip(rows_area);
        let restart_h = if self.accounts_restart_note.is_some() {
            m.px(46)
        } else {
            0
        };
        // Refresh and sign-in progress lines stay pinned under the list; account rows
        // scroll above them.
        let refresh_lines: Vec<String> = self.refresh_lines.iter().cloned().collect();
        let sign_in_lines: Vec<String> = self.sign_in_rows.iter().cloned().collect();
        let line_h = m.px(16);
        let list_avail = (rows_area.h - restart_h).max(0);
        let refresh_h = (refresh_lines.len() as i32 * line_h).min(list_avail);
        let sign_in_h = (sign_in_lines.len() as i32 * line_h)
            .min((list_avail - refresh_h).max(0));
        let rows_view = Rect::new(
            rows_area.x,
            rows_area.y,
            rows_area.w,
            (list_avail - refresh_h - sign_in_h).max(0),
        );
        // Pixel scroll over a mixed list of section eyebrows and account rows.
        let items = account_drawer_items(&self.accounts);
        let content_h: i32 = items
            .iter()
            .map(|item| match item {
                AccountDrawerItem::Section(..) => m.px(ACCOUNT_SECTION_H),
                AccountDrawerItem::Row(_) => m.px(ACCOUNT_ROW_H),
            })
            .sum();
        let scroll_max = (content_h - rows_view.h).max(0);
        self.accounts_scroll = self.accounts_scroll.clamp(0, scroll_max);
        self.accounts_scroll_max = scroll_max;
        let row_w = rows_area.w - if self.accounts_scroll_max > 0 { m.px(8) } else { 0 };
        if let Some(err) = self.accounts_error.clone() {
            let h = r.text_block(
                &err,
                Rect::new(rows_area.x, rows_area.y, rows_area.w, rows_view.h.min(m.px(56)).max(0)),
                FontRole::Caption,
                theme::WARNING,
            );
            let next_y = rows_area.y + h + m.px(4);
            if next_y + m.px(16) <= rows_view.bottom() {
                r.text_block(
                    "Use offline mode below, or fix the store JSON and press Reload.",
                    Rect::new(rows_area.x, next_y, rows_area.w, (rows_view.bottom() - next_y).max(0)),
                    FontRole::Caption,
                    theme::TEXT_MUTED,
                );
            }
        } else if self.accounts.is_empty() {
            r.text_block(
                "No accounts yet. Sign in with Lunar Client or Microsoft, then press Reload or Import Lunar.",
                Rect::new(rows_area.x, rows_area.y, rows_area.w, rows_view.h),
                FontRole::Caption,
                theme::TEXT_MUTED,
            );
        } else {
            let section_h = m.px(ACCOUNT_SECTION_H);
            let slot_h = m.px(ACCOUNT_ROW_H);
            let card_h = slot_h - m.px(8);
            let mut iy = rows_view.y - self.accounts_scroll;
            for item in &items {
                match *item {
                    AccountDrawerItem::Section(section, count) => {
                        let slot = Rect::new(rows_area.x, iy, row_w, section_h);
                        if slot.y >= rows_view.y && slot.bottom() <= rows_view.bottom() {
                            let label = format!("{}  ·  {count}", section.label());
                            r.text(
                                &label,
                                Rect::new(slot.x, slot.y + m.px(4), slot.w, slot.h - m.px(4)),
                                FontRole::CaptionSemibold,
                                theme::ACCENT,
                                Align::Left,
                            );
                        }
                        iy += section_h;
                    }
                    AccountDrawerItem::Row(index) => {
                        let slot = Rect::new(rows_area.x, iy, row_w, slot_h);
                        if slot.y >= rows_view.y && slot.bottom() <= rows_view.bottom() {
                            self.paint_account_row(r, slot, index, card_h, now);
                        }
                        iy += slot_h;
                    }
                }
            }
            if self.accounts_scroll_max > 0 {
                let bar_w = m.px(3);
                r.scrollbar(
                    Rect::new(rows_area.right() - bar_w, rows_view.y, bar_w, rows_view.h),
                    self.accounts_scroll as usize,
                    rows_view.h as usize,
                    content_h as usize,
                );
            }
        }
        // Refresh progress/result lines (pinned below the scrolling rows).
        let mut ry = rows_view.bottom();
        for line in &refresh_lines {
            if ry + line_h > rows_area.bottom() - restart_h {
                break;
            }
            r.text(
                line,
                Rect::new(rows_area.x, ry, rows_area.w, line_h),
                FontRole::Caption,
                theme::TEXT_DIM,
                Align::Left,
            );
            ry += line_h;
        }
        // Microsoft sign-in rows (code, waiting, result) under the refresh lines.
        for line in &sign_in_lines {
            if ry + line_h > rows_area.bottom() - restart_h {
                break;
            }
            r.text(
                line,
                Rect::new(rows_area.x, ry, rows_area.w, line_h),
                FontRole::Caption,
                if line.starts_with("Enter ") {
                    theme::ACCENT
                } else {
                    theme::TEXT_DIM
                },
                Align::Left,
            );
            ry += line_h;
        }
        // Restart-Lunar warning (reserved strip at the bottom of the list area).
        if let Some(note) = self.accounts_restart_note.clone() {
            let note_y = rows_area.bottom() - restart_h + m.px(4);
            let note_h = (rows_area.bottom() - note_y).max(0);
            if note_h > m.px(10) {
                r.text_block(
                    &note,
                    Rect::new(rows_area.x, note_y, rows_area.w, note_h),
                    FontRole::Caption,
                    theme::WARNING,
                );
            }
        }
        r.pop_clip(saved_list);

        // ---- offline mode --------------------------------------------------
        let mut oy = offline_y + m.px(10);
        r.text(
            "OFFLINE MODE",
            Rect::new(x, oy, cw / 2, m.px(16)),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );
        let mode_text = format!("active: {}", self.account_summary());
        let mode_w = r.text_width(&mode_text, FontRole::Caption);
        let offline_active = self.config.account.mode.trim().eq_ignore_ascii_case("offline");
        r.text(
            &mode_text,
            Rect::new(x + cw - mode_w - m.px(2), oy, mode_w + m.px(4), m.px(16)),
            FontRole::Caption,
            if offline_active {
                theme::SUCCESS
            } else {
                theme::TEXT_MUTED
            },
            Align::Right,
        );
        oy += m.px(20);
        let obw = m.px(104);
        let obh = m.px(32);
        let ob_rect = Rect::new(x + cw - obw, oy, obw, obh);
        let input_rect = Rect::new(x, oy, (cw - obw - m.px(8)).max(m.px(80)), obh);
        self.paint_input_field(r, input_rect, Field::OfflineName, "Player", FontRole::Body);
        self.button(
            r,
            ob_rect,
            "Use offline",
            if offline_active {
                ButtonKind::Secondary
            } else {
                ButtonKind::Primary
            },
            FontRole::BodySemibold,
            Action::UseOffline,
        );
        oy += obh + m.px(8);
        r.text(
            "1–16 characters, stored in launcher.json. Pick any Lunar account above to switch back online.",
            Rect::new(x, oy, cw, m.px(16)),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
        oy += m.px(16) + m.px(6);
        if let Some((tone, note)) = self.accounts_notice.clone() {
            let max_h = (footer_y - m.px(4) - oy).max(0);
            if max_h > m.px(12) {
                r.text_block(
                    &note,
                    Rect::new(x, oy, cw, max_h),
                    FontRole::Caption,
                    tone_color(tone),
                );
            }
        }

        // ---- footer --------------------------------------------------------
        let btn_h = m.px(28);
        let gap = m.px(8);
        let reload_rect = Rect::new(x, footer_y, m.px(92), btn_h);
        self.button(
            r,
            reload_rect,
            "Reload",
            ButtonKind::Secondary,
            FontRole::CaptionSemibold,
            Action::ReloadAccounts,
        );
        let sign_in_rect = Rect::new(
            reload_rect.right() + gap,
            footer_y,
            (cw - reload_rect.w - gap).max(0),
            btn_h,
        );
        if self.sign_in.is_some() {
            self.button(
                r,
                sign_in_rect,
                "Cancel sign-in",
                ButtonKind::Secondary,
                FontRole::CaptionSemibold,
                Action::CancelSignIn,
            );
        } else {
            self.button(
                r,
                sign_in_rect,
                "Add Microsoft account",
                ButtonKind::Primary,
                FontRole::CaptionSemibold,
                Action::AddMicrosoftAccount,
            );
        }

        let row2 = footer_y + btn_h + m.px(6);
        let third = (cw - gap * 2).max(0) / 3;
        let import_lunar = Rect::new(x, row2, third, btn_h);
        self.button(
            r,
            import_lunar,
            "Import Lunar",
            ButtonKind::Secondary,
            FontRole::CaptionSemibold,
            Action::ImportLunarAccounts,
        );
        let alt = Rect::new(import_lunar.right() + gap, row2, third, btn_h);
        self.button(
            r,
            alt,
            "Alt manager",
            ButtonKind::Secondary,
            FontRole::CaptionSemibold,
            Action::AddFromAltManager,
        );
        let due = Rect::new(alt.right() + gap, row2, (x + cw - alt.right() - gap).max(0), btn_h);
        self.button(
            r,
            due,
            "Refresh due",
            ButtonKind::Secondary,
            FontRole::CaptionSemibold,
            Action::RefreshDueAccounts,
        );

        let row3 = row2 + btn_h + m.px(6);
        let half = (cw - gap).max(0) / 2;
        let export = Rect::new(x, row3, half, btn_h);
        self.button(
            r,
            export,
            "Export JSON",
            ButtonKind::Ghost,
            FontRole::CaptionSemibold,
            Action::ExportAccountsJson,
        );
        let import = Rect::new(export.right() + gap, row3, (x + cw - export.right() - gap).max(0), btn_h);
        self.button(
            r,
            import,
            "Import JSON",
            ButtonKind::Ghost,
            FontRole::CaptionSemibold,
            Action::ImportAccountsJson,
        );

        let caption_y = row3 + btn_h + m.px(5);
        if caption_y + m.px(14) <= drawer.bottom() - m.px(4) {
            let caption = format!("export file: {}", self.accounts_export_path().display());
            let text = r.ellipsize(&caption, cw, FontRole::Caption);
            r.text(
                &text,
                Rect::new(x, caption_y, cw, m.px(14)),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Left,
            );
        }
        r.pop_clip(saved);
    }

    /// One merged account card: identity, rank/skin metadata, expiry badge and
    /// the per-row Switch / Refresh / Remove actions.
    fn paint_account_row(
        &mut self,
        r: &mut Renderer,
        slot: Rect,
        index: usize,
        card_h: i32,
        now: u64,
    ) {
        let Some(summary) = self.accounts.get(index).cloned() else {
            return;
        };
        let m = r.metrics();
        let card = Rect::new(slot.x, slot.y, slot.w, card_h);
        let radius = m.px(theme::RADIUS_BUTTON);
        let active = summary.active || summary.lunar_active;
        r.round_rect(
            card,
            radius,
            theme::RAISED,
            Some(if active { theme::ACCENT } else { theme::BORDER }),
        );

        let ar = m.px(12);
        let acx = card.x + m.px(14) + ar;
        let acy = card.y + m.px(12) + ar;
        r.fill_circle(acx, acy, ar, if active { theme::ACCENT } else { theme::HOVER });
        r.text(
            &account_glyph(&summary),
            Rect::new(acx - ar, acy - ar, ar * 2, ar * 2),
            FontRole::CaptionSemibold,
            if active { theme::BG } else { theme::TEXT },
            Align::Center,
        );

        let tag = if active { "ACTIVE" } else { "" };
        let tag_w = if tag.is_empty() {
            0
        } else {
            r.text_width(tag, FontRole::CaptionSemibold) + m.px(4)
        };
        let name_x = acx + ar + m.px(10);
        let name_w = (card.right() - m.px(12) - tag_w - name_x).max(0);
        r.text(
            summary.display_name(),
            Rect::new(name_x, card.y + m.px(7), name_w, m.px(20)),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        if !tag.is_empty() {
            r.text(
                tag,
                Rect::new(card.right() - m.px(12) - tag_w, card.y + m.px(8), tag_w, m.px(16)),
                FontRole::CaptionSemibold,
                theme::SUCCESS,
                Align::Right,
            );
        }
        r.text(
            &account_meta_line(&summary),
            Rect::new(name_x, card.y + m.px(27), (card.right() - m.px(12) - name_x).max(0), m.px(15)),
            FontRole::Caption,
            theme::TEXT_DIM,
            Align::Left,
        );
        let (exp_text, exp_state) = accounts::expiry_text(summary.expires_at, now);
        let exp_color = match exp_state {
            ExpiryState::Valid => theme::SUCCESS,
            ExpiryState::Expiring => theme::WARNING,
            ExpiryState::Expired => theme::DANGER,
            ExpiryState::Unknown => theme::TEXT_MUTED,
        };
        r.text(
            &exp_text,
            Rect::new(name_x, card.y + m.px(43), (card.right() - m.px(12) - name_x).max(0), m.px(15)),
            FontRole::Caption,
            exp_color,
            Align::Left,
        );

        let gap = m.px(6);
        let btn_h = m.px(22);
        let btn_w = (card.w - m.px(20) - gap * 2) / 3;
        let by = card.bottom() - m.px(9) - btn_h;
        let switch = Rect::new(card.x + m.px(10), by, btn_w, btn_h);
        if active {
            self.paint_disabled_button(r, switch, "Active", FontRole::CaptionSemibold);
        } else {
            self.button(
                r,
                switch,
                "Switch",
                ButtonKind::Primary,
                FontRole::CaptionSemibold,
                Action::SwitchAccount(index),
            );
        }
        let refresh = Rect::new(switch.right() + gap, by, btn_w, btn_h);
        if self.refreshing.as_deref() == summary.lunar_local_id.as_deref()
            && summary.lunar_local_id.is_some()
        {
            self.paint_disabled_button(r, refresh, "Refreshing…", FontRole::CaptionSemibold);
        } else if summary.refreshable {
            self.button(
                r,
                refresh,
                "Refresh",
                ButtonKind::Secondary,
                FontRole::CaptionSemibold,
                Action::RefreshAccount(index),
            );
        } else {
            r.text(
                "No token",
                refresh,
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Center,
            );
        }
        let remove = Rect::new(refresh.right() + gap, by, (card.right() - m.px(10) - refresh.right() - gap).max(0), btn_h);
        self.button(
            r,
            remove,
            "Remove",
            ButtonKind::Ghost,
            FontRole::CaptionSemibold,
            Action::RemoveAccount(index),
        );
    }

    fn paint_settings(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let inner = l.inner;
        let pad = m.px(16);
        let y = self.paint_screen_header(r, l, "Settings", Screen::Settings.subtitle());

        // ---- search row ---------------------------------------------------
        let search_h = m.px(32);
        let clear_w = if self.settings_search.is_empty() { 0 } else { m.px(64) };
        let gap = if clear_w > 0 { m.px(8) } else { 0 };
        let input = Rect::new(inner.x, y, (inner.w - clear_w - gap).max(0), search_h);
        self.paint_input_field(
            r,
            input,
            Field::SettingsSearch,
            "Search settings by name, description or keyword…",
            FontRole::Body,
        );
        if clear_w > 0 {
            self.button(
                r,
                Rect::new(input.right() + gap, y, clear_w, search_h),
                "Clear",
                ButtonKind::Secondary,
                FontRole::CaptionSemibold,
                Action::ClearSettingsSearch,
            );
        }
        let matched = SETTINGS_ROWS
            .iter()
            .filter(|spec| settings_match(&self.settings_search, spec))
            .count();
        let count_text = format!("{matched} of {} settings", SETTINGS_ROWS.len());
        let count_w = r.text_width(&count_text, FontRole::Caption);
        if clear_w == 0 && inner.right() - count_w > input.right() + m.px(12) {
            r.text(
                &count_text,
                Rect::new(inner.right() - count_w, y, count_w + m.px(2), search_h),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Right,
            );
        }
        let y = y + search_h + m.px(10);

        // ---- scrollable grouped list --------------------------------------
        let card = Rect::new(inner.x, y, inner.w, (inner.bottom() - y).max(0));
        if card.h < m.px(80) {
            return;
        }
        self.paint_card(r, card);
        let viewport = Rect::new(
            card.x + pad,
            card.y + pad,
            (card.w - pad * 2).max(0),
            (card.h - pad * 2).max(0),
        );
        let visible: Vec<&SettingSpec> = SETTINGS_ROWS
            .iter()
            .filter(|spec| settings_match(&self.settings_search, spec))
            .collect();
        let row_h = m.px(SETTINGS_ROW_H);
        let section_h = m.px(SETTINGS_SECTION_H);
        let content_h = settings_content_height(&visible, row_h, section_h);
        self.settings_scroll_max = (content_h - viewport.h).max(0);
        self.settings_scroll = self.settings_scroll.clamp(0, self.settings_scroll_max);

        let saved = r.push_clip(viewport);
        let mut ry = viewport.y - self.settings_scroll;
        let mut last_section = "";
        for spec in &visible {
            if spec.section != last_section {
                if ry + section_h > viewport.y && ry < viewport.bottom() {
                    r.text(
                        spec.section,
                        Rect::new(viewport.x + m.px(4), ry + m.px(12), viewport.w, m.px(14)),
                        FontRole::CaptionSemibold,
                        theme::ACCENT,
                        Align::Left,
                    );
                }
                ry += section_h;
                last_section = spec.section;
            }
            let row = Rect::new(viewport.x, ry, viewport.w, row_h);
            if row.bottom() > viewport.y && row.y < viewport.bottom() {
                self.paint_setting_row(r, row, spec);
            }
            ry += row_h;
        }
        if visible.is_empty() {
            r.text(
                "No settings match the search.",
                Rect::new(viewport.x, viewport.y, viewport.w, m.px(20)),
                FontRole::Body,
                theme::TEXT_MUTED,
                Align::Left,
            );
        }
        r.pop_clip(saved);

        if self.settings_scroll_max > 0 {
            let bar_w = m.px(3);
            r.scrollbar(
                Rect::new(card.right() - bar_w - m.px(4), viewport.y, bar_w, viewport.h),
                self.settings_scroll as usize,
                (viewport.h / row_h).max(1) as usize,
                ((content_h + row_h - 1) / row_h).max(1) as usize,
            );
        }
    }

    fn paint_setting_row(&mut self, r: &mut Renderer, row: Rect, spec: &SettingSpec) {
        let m = r.metrics();
        let control_w =
            Self::setting_control_width(m, spec.control).min((row.w - m.px(120)).max(m.px(60)));
        let control = Rect::new(
            row.right() - control_w,
            row.y + (row.h - m.px(28)) / 2,
            control_w,
            m.px(28),
        );
        let text_w = (control.x - m.px(16) - row.x).max(0);
        r.text(
            spec.name,
            Rect::new(row.x + m.px(4), row.y + m.px(8), text_w, m.px(18)),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        let desc = r.ellipsize(spec.description, text_w, FontRole::Caption);
        r.text(
            &desc,
            Rect::new(row.x + m.px(4), row.y + m.px(27), text_w, m.px(14)),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
        self.paint_setting_control(r, spec.control, control);
        r.line(
            row.x,
            row.bottom() - 1,
            row.right(),
            row.bottom() - 1,
            theme::BORDER_SOFT,
        );
    }

    fn paint_setting_control(&mut self, r: &mut Renderer, control: SettingControl, rect: Rect) {
        let m = r.metrics();
        match control {
            SettingControl::VersionStepper => {
                let version = self.config.version_id.clone();
                let can_cycle = self.versions.len() > 1;
                self.paint_stepper(
                    r,
                    rect,
                    &version,
                    Action::VersionPrev,
                    Action::VersionNext,
                    can_cycle,
                    can_cycle,
                    m.px(80),
                );
            }
            SettingControl::GameDirInput => self.paint_input_field(
                r,
                rect,
                Field::GameDir,
                field_placeholder(Field::GameDir),
                FontRole::Mono,
            ),
            SettingControl::IsolateToggle => {
                let on = self.config.isolate_versions;
                self.chip_button(
                    r,
                    rect,
                    if on { "On" } else { "Off" },
                    on,
                    Action::ToggleIsolateVersions,
                );
            }
            SettingControl::AssetsCycle => {
                let mode = self.config.assets_mode.trim().to_string();
                let label = if mode.is_empty() { "default".to_string() } else { mode };
                let active = !label.eq_ignore_ascii_case("default");
                self.chip_button(r, rect, &label, active, Action::CycleAssetsMode);
            }
            SettingControl::MemoryStepper => {
                let memory = self.global_memory_mb();
                self.paint_stepper(
                    r,
                    rect,
                    &format!("{memory}m"),
                    Action::MemoryDown,
                    Action::MemoryUp,
                    memory > MEMORY_MIN_MB,
                    memory < MEMORY_MAX_MB,
                    m.px(64),
                );
            }
            SettingControl::MemoryPresets => {
                let memory = self.global_memory_mb();
                let mut x = rect.x;
                let chip_w = m.px(54);
                for preset in MEMORY_PRESETS_MB {
                    self.chip_button(
                        r,
                        Rect::new(x, rect.y, chip_w, rect.h),
                        &format!("{}G", preset / 1024),
                        memory == preset,
                        Action::MemoryPreset(preset),
                    );
                    x += chip_w + m.px(4);
                }
                let detect = Rect::new(x, rect.y, (rect.right() - x).max(m.px(60)), rect.h);
                self.button(
                    r,
                    detect,
                    "Detect",
                    ButtonKind::Secondary,
                    FontRole::CaptionSemibold,
                    Action::MemoryDetect,
                );
            }
            SettingControl::ResolutionStepper => {
                let width = self.config.resolution.width;
                let height = self.config.resolution.height;
                let half = (rect.w - m.px(8)) / 2;
                self.paint_stepper(
                    r,
                    Rect::new(rect.x, rect.y, half, rect.h),
                    &if width == 0 { "auto".to_string() } else { width.to_string() },
                    Action::ResolutionWidthDown,
                    Action::ResolutionWidthUp,
                    true,
                    true,
                    m.px(48),
                );
                self.paint_stepper(
                    r,
                    Rect::new(rect.x + half + m.px(8), rect.y, half, rect.h),
                    &if height == 0 { "auto".to_string() } else { height.to_string() },
                    Action::ResolutionHeightDown,
                    Action::ResolutionHeightUp,
                    true,
                    true,
                    m.px(48),
                );
            }
            SettingControl::ResolutionPresets => {
                let mut x = rect.x;
                let chip_w = m.px(70);
                for (width, height) in RESOLUTION_PRESETS {
                    let active = self.config.resolution.width == width
                        && self.config.resolution.height == height;
                    self.chip_button(
                        r,
                        Rect::new(x, rect.y, chip_w, rect.h),
                        &format!("{height}p"),
                        active,
                        Action::ResolutionPreset(width, height),
                    );
                    x += chip_w + m.px(4);
                }
            }
            SettingControl::FullscreenToggle => {
                let on = self.config.resolution.fullscreen;
                self.chip_button(
                    r,
                    rect,
                    if on { "On" } else { "Off" },
                    on,
                    Action::ToggleFullscreen,
                );
            }
            SettingControl::ExtraJvmInput => self.paint_input_field(
                r,
                rect,
                Field::ExtraJvmArgs,
                field_placeholder(Field::ExtraJvmArgs),
                FontRole::Mono,
            ),
            SettingControl::LowLatencyToggle(field) => {
                let on = field.get(&self.config.low_latency);
                self.chip_button(
                    r,
                    rect,
                    if on { "On" } else { "Off" },
                    on,
                    Action::LowLatencyToggle(field),
                );
            }
            SettingControl::JvmTuningToggle(field) => {
                let on = field.get(&self.config.jvm_tuning);
                self.chip_button(
                    r,
                    rect,
                    if on { "On" } else { "Off" },
                    on,
                    Action::JvmTuningToggle(field),
                );
            }
            SettingControl::JvmPauseStepper => {
                let pause = self
                    .config
                    .jvm_tuning
                    .max_gc_pause_millis
                    .unwrap_or(crate::launch::GC_PAUSE_DEFAULT_MS);
                self.paint_stepper(
                    r,
                    rect,
                    &format!("{pause} ms"),
                    Action::JvmPauseDown,
                    Action::JvmPauseUp,
                    pause > crate::launch::GC_PAUSE_MIN_MS,
                    pause < crate::launch::GC_PAUSE_MAX_MS,
                    m.px(64),
                );
            }
            SettingControl::JvmCollectorCycle => {
                let zgc = self
                    .config
                    .jvm_tuning
                    .collector
                    .trim()
                    .eq_ignore_ascii_case(COLLECTOR_ZGC);
                self.chip_button(
                    r,
                    rect,
                    if zgc { "ZGC" } else { "G1" },
                    zgc,
                    Action::JvmCollectorCycle,
                );
            }
            SettingControl::OptiFineToggle(field) => {
                let on = field.get(&self.config.optifine);
                self.chip_button(
                    r,
                    rect,
                    if on { "On" } else { "Off" },
                    on,
                    Action::OptiFineToggle(field),
                );
            }
            SettingControl::OptifineToggle(field) => {
                let on = field.get(&self.config.optifine);
                self.chip_button(
                    r,
                    rect,
                    if on { "On" } else { "Off" },
                    on,
                    Action::OptifineToggle(field),
                );
            }
            SettingControl::OptiFineAaStepper | SettingControl::OptiFineAaLevelStepper => {
                let level = self.config.optifine.aa_level;
                self.paint_stepper(
                    r,
                    rect,
                    &level.to_string(),
                    Action::OptiFineAaDown,
                    Action::OptiFineAaUp,
                    level > 0,
                    level < OPTIFINE_AA_LEVEL_MAX,
                    m.px(48),
                );
            }
            SettingControl::OptiFineChunkUpdatesStepper | SettingControl::OptiFineChunkUpdateStepper => {
                let n = self.config.optifine.chunk_updates;
                self.paint_stepper(
                    r,
                    rect,
                    &n.to_string(),
                    Action::OptiFineChunkUpdatesDown,
                    Action::OptiFineChunkUpdatesUp,
                    n > OPTIFINE_CHUNK_UPDATES_MIN,
                    n < OPTIFINE_CHUNK_UPDATES_MAX,
                    m.px(48),
                );
            }
            SettingControl::OptiFineMipmapsStepper
            | SettingControl::OptiFineMipmapStepper
            | SettingControl::OptiFineMipmapLevelsStepper => {
                let n = self.config.optifine.mipmap_levels;
                self.paint_stepper(
                    r,
                    rect,
                    &n.to_string(),
                    Action::OptiFineMipmapsDown,
                    Action::OptiFineMipmapsUp,
                    n > 0,
                    n < OPTIFINE_MIPMAP_LEVELS_MAX,
                    m.px(48),
                );
            }
            SettingControl::ResetOptiFine => {
                let btn = Rect::new(rect.x, rect.y, m.px(190).min(rect.w), rect.h);
                self.button(
                    r,
                    btn,
                    "Reset to Lunar defaults",
                    ButtonKind::Secondary,
                    FontRole::CaptionSemibold,
                    Action::ResetOptiFineToLunar,
                );
            }
            SettingControl::FpsStepper => {
                let cap = self.config.low_latency.fps_cap;
                let text = if cap == 0 { "auto".to_string() } else { cap.to_string() };
                self.paint_stepper(
                    r,
                    rect,
                    &text,
                    Action::LowLatencyFpsDown,
                    Action::LowLatencyFpsUp,
                    cap > 0,
                    cap < crate::launch::FPS_CAP_MAX,
                    m.px(48),
                );
            }
            SettingControl::PreRenderStepper => {
                let frames = self.config.low_latency.pre_rendered_frames;
                self.paint_stepper(
                    r,
                    rect,
                    &frames.to_string(),
                    Action::LowLatencyPreRenderDown,
                    Action::LowLatencyPreRenderUp,
                    frames > 1,
                    frames < 8,
                    m.px(40),
                );
            }
            SettingControl::JavaPathInput => self.paint_input_field(
                r,
                rect,
                Field::JavaPath,
                field_placeholder(Field::JavaPath),
                FontRole::Mono,
            ),
            SettingControl::JavaAutoDownloadToggle => {
                let on = self.config.java.auto_download;
                self.chip_button(
                    r,
                    rect,
                    if on { "On" } else { "Off" },
                    on,
                    Action::ToggleJavaAutoDownload,
                );
            }
            SettingControl::JavaStore => {
                let dir = PathBuf::from(self.config.effective_game_dir())
                    .join("runtime")
                    .join(crate::jre::LEGACY_COMPONENT);
                let text_w = (rect.w - m.px(72)).max(0);
                let text = r.ellipsize(&dir.display().to_string(), text_w, FontRole::Micro);
                r.text(
                    &text,
                    Rect::new(rect.x, rect.y, text_w, rect.h),
                    FontRole::Micro,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
                let open = Rect::new(rect.right() - m.px(64), rect.y, m.px(64), rect.h);
                self.button(
                    r,
                    open,
                    "Open",
                    ButtonKind::Secondary,
                    FontRole::CaptionSemibold,
                    Action::OpenJavaStore,
                );
            }
            SettingControl::AfterLaunchCycle => {
                let label = match AfterLaunch::from_config(&self.config.after_launch) {
                    AfterLaunch::Hide => "Hide",
                    AfterLaunch::Minimize => "Minimize",
                    AfterLaunch::Keep => "Keep",
                };
                self.chip_button(r, rect, label, false, Action::ToggleAfterLaunch);
            }
            SettingControl::HideToTrayToggle => {
                let on = self.config.hide_to_tray;
                self.chip_button(
                    r,
                    rect,
                    if on { "On" } else { "Off" },
                    on,
                    Action::ToggleHideToTray,
                );
            }
            SettingControl::AutoUpdateToggle => {
                let on = self.config.auto_update;
                self.chip_button(
                    r,
                    rect,
                    if on { "On" } else { "Off" },
                    on,
                    Action::ToggleAutoUpdate,
                );
            }
            SettingControl::UpdateChannelInput => self.paint_input_field(
                r,
                rect,
                Field::UpdateChannel,
                field_placeholder(Field::UpdateChannel),
                FontRole::Body,
            ),
            SettingControl::MirrorToggle => {
                let on = self.config.mirror_to_lunar;
                self.chip_button(
                    r,
                    rect,
                    if on { "On" } else { "Off" },
                    on,
                    Action::ToggleMirrorToLunar,
                );
            }
            SettingControl::UpdateButtons => {
                let half = (rect.w - m.px(8)) / 2;
                self.button(
                    r,
                    Rect::new(rect.x, rect.y, half, rect.h),
                    "Check",
                    ButtonKind::Primary,
                    FontRole::CaptionSemibold,
                    Action::CheckUpdates,
                );
                let apply = Rect::new(rect.x + half + m.px(8), rect.y, half, rect.h);
                let apply_enabled = self
                    .update_plan
                    .as_ref()
                    .map_or(false, |plan| !plan.up_to_date && !plan.blocked_by_min);
                if apply_enabled {
                    self.button(
                        r,
                        apply,
                        "Apply",
                        ButtonKind::Secondary,
                        FontRole::CaptionSemibold,
                        Action::ApplyUpdate,
                    );
                } else {
                    self.paint_disabled_button(r, apply, "Apply", FontRole::CaptionSemibold);
                }
            }
            SettingControl::InstallInfo => {
                let marker = self.marker_version.clone().unwrap_or_else(|| "none".to_string());
                let text = format!("marker {marker}");
                let text_w = (rect.w - m.px(88)).max(0);
                r.text(
                    &text,
                    Rect::new(rect.x, rect.y, text_w, rect.h),
                    FontRole::Caption,
                    theme::TEXT_DIM,
                    Align::Left,
                );
                let open = Rect::new(rect.right() - m.px(80), rect.y, m.px(80), rect.h);
                self.button(
                    r,
                    open,
                    "Open folder",
                    ButtonKind::Secondary,
                    FontRole::CaptionSemibold,
                    Action::OpenInstallFolder,
                );
            }
            SettingControl::RegisterProtocol => self.button(
                r,
                rect,
                "Register",
                ButtonKind::Secondary,
                FontRole::CaptionSemibold,
                Action::RegisterProtocol,
            ),
            SettingControl::FolderButtons => {
                let mut x = rect.x;
                for (label, action) in [
                    ("Data", Action::OpenDataFolder),
                    ("Logs", Action::OpenLogsFolder),
                    ("Lunar", Action::OpenLunarFolder),
                ] {
                    let w = m.px(92);
                    self.button(
                        r,
                        Rect::new(x, rect.y, w, rect.h),
                        label,
                        ButtonKind::Secondary,
                        FontRole::CaptionSemibold,
                        action,
                    );
                    x += w + m.px(6);
                }
            }
            SettingControl::ResetLunar => self.button(
                r,
                rect,
                "Reset",
                ButtonKind::Secondary,
                FontRole::CaptionSemibold,
                Action::ResetFromLunar,
            ),
            SettingControl::AboutInfo => {
                let line = format!("{}  ·  {}", theme::VERSION_LABEL, self.paths.own.display());
                let cut = r.ellipsize(&line, rect.w, FontRole::Micro);
                r.text(
                    &cut,
                    Rect::new(rect.x, rect.y + m.px(3), rect.w, m.px(12)),
                    FontRole::Micro,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
                let line2 = format!(
                    "install {}  ·  {}×{} window",
                    self.install_root().display(),
                    self.config.window.width,
                    self.config.window.height
                );
                let cut2 = r.ellipsize(&line2, rect.w, FontRole::Micro);
                r.text(
                    &cut2,
                    Rect::new(rect.x, rect.y + m.px(15), rect.w, m.px(12)),
                    FontRole::Micro,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
            }
        }
    }

    /// Preferred control width (DIPs) for one Settings row.
    fn setting_control_width(m: Metrics, control: SettingControl) -> i32 {
        match control {
            SettingControl::VersionStepper => m.px(170),
            SettingControl::GameDirInput
            | SettingControl::JavaPathInput
            | SettingControl::UpdateChannelInput
            | SettingControl::ExtraJvmInput => m.px(340),
            SettingControl::IsolateToggle
            | SettingControl::FullscreenToggle
            | SettingControl::JavaAutoDownloadToggle
            | SettingControl::HideToTrayToggle
            | SettingControl::AutoUpdateToggle
            | SettingControl::MirrorToggle => m.px(64),
            SettingControl::AssetsCycle => m.px(110),
            SettingControl::MemoryStepper => m.px(150),
            SettingControl::MemoryPresets => m.px(300),
            SettingControl::ResolutionStepper => m.px(240),
            SettingControl::ResolutionPresets => m.px(228),
            SettingControl::LowLatencyToggle(_) | SettingControl::JvmTuningToggle(_) => m.px(64),
            SettingControl::FpsStepper | SettingControl::PreRenderStepper => m.px(130),
            SettingControl::JvmPauseStepper => m.px(150),
            SettingControl::JvmCollectorCycle => m.px(80),
            SettingControl::OptiFineToggle(_) | SettingControl::OptifineToggle(_) => m.px(64),
            SettingControl::OptiFineAaStepper
            | SettingControl::OptiFineAaLevelStepper
            | SettingControl::OptiFineChunkUpdatesStepper
            | SettingControl::OptiFineChunkUpdateStepper
            | SettingControl::OptiFineMipmapsStepper
            | SettingControl::OptiFineMipmapStepper
            | SettingControl::OptiFineMipmapLevelsStepper => m.px(130),
            SettingControl::ResetOptiFine => m.px(190),
            SettingControl::JavaStore => m.px(300),
            SettingControl::AfterLaunchCycle => m.px(110),
            SettingControl::UpdateButtons => m.px(280),
            SettingControl::InstallInfo => m.px(280),
            SettingControl::RegisterProtocol => m.px(150),
            SettingControl::FolderButtons => m.px(300),
            SettingControl::ResetLunar => m.px(190),
            SettingControl::AboutInfo => m.px(320),
        }
    }

    /// Minus / value / plus stepper used by every numeric Settings row.
    fn paint_stepper(
        &mut self,
        r: &mut Renderer,
        rect: Rect,
        value: &str,
        down: Action,
        up: Action,
        down_enabled: bool,
        up_enabled: bool,
        value_w_requested: i32,
    ) {
        let m = r.metrics();
        let step = m.px(26);
        let plus = Rect::new(
            rect.right() - step,
            rect.y + (rect.h - step) / 2,
            step,
            step,
        );
        let value_w = value_w_requested.min((rect.w - step * 2 - m.px(8)).max(m.px(24)));
        let value_rect = Rect::new(plus.x - m.px(4) - value_w, rect.y, value_w, rect.h);
        let minus = Rect::new(
            value_rect.x - m.px(4) - step,
            rect.y + (rect.h - step) / 2,
            step,
            step,
        );
        self.stepper_button(r, minus, "-", down, down_enabled);
        r.text(
            value,
            value_rect,
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Center,
        );
        self.stepper_button(r, plus, "+", up, up_enabled);
    }


    fn stepper_button(
        &mut self,
        r: &mut Renderer,
        rect: Rect,
        glyph: &str,
        action: Action,
        enabled: bool,
    ) {
        let m = r.metrics();
        let (hovered, pressed) = if enabled {
            self.button_state(&action)
        } else {
            (false, false)
        };
        let bg = if !enabled {
            theme::PANEL
        } else {
            r.interactive_fill(
                theme::RAISED,
                theme::HOVER,
                theme::HOVER,
                hovered,
                pressed,
            )
        };
        let fg = if !enabled {
            theme::TEXT_MUTED
        } else {
            theme::TEXT
        };
        let radius = m.px(theme::RADIUS_SMALL);
        r.round_rect(rect, radius, bg, Some(theme::BORDER_SOFT));
        r.text(glyph, rect, FontRole::Brand, fg, Align::Center);
        if enabled {
            self.register(rect, action);
        }
    }
}

/// One memory-stepper click, clamped to the supported range.
pub fn step_memory(current: u32, delta: i32) -> u32 {
    step_clamped(current, delta, MEMORY_MIN_MB, MEMORY_MAX_MB, MEMORY_STEP_MB)
}

/// One stepper click on a `step`-grid value, clamped to `min..=max`.
pub fn step_clamped(current: u32, delta: i32, min: u32, max: u32, step: u32) -> u32 {
    let next = current as i64 + delta as i64;
    let clamped = next.clamp(min as i64, max as i64) as u32;
    // Snap onto the grid so a Lunar-provided odd value lands on a stepper position.
    let offset = clamped.saturating_sub(min);
    min + (offset / step.max(1)) * step.max(1)
}

/// Clamp a list scroll offset to `0..=len - visible` (0 when everything fits).
pub fn clamp_scroll(offset: usize, len: usize, visible: usize) -> usize {
    offset.min(len.saturating_sub(visible))
}

/// Status line for a finished Lunar import: new / updated / skipped / failed counts.
pub fn lunar_import_outcome_text(outcome: &LunarImportOutcome) -> String {
    let mut created = 0usize;
    let mut updated = 0usize;
    for item in &outcome.preview.items {
        if !outcome.imported.iter().any(|name| name == &item.target_name) {
            continue;
        }
        match item.action {
            LunarImportAction::Create => created += 1,
            LunarImportAction::Update => updated += 1,
            LunarImportAction::Skip => {}
        }
    }
    format!(
        "Lunar import: {created} new, {updated} updated, {} skipped, {} failed.",
        outcome.preview.skip_count(),
        outcome.failures.len()
    )
}

/// One source section of the Accounts drawer: accounts in our store first, then
/// the Lunar-only identities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountSection {
    Ojbs,
    Lunar,
}

impl AccountSection {
    pub fn label(self) -> &'static str {
        match self {
            AccountSection::Ojbs => "OJBS ACCOUNTS",
            AccountSection::Lunar => "LUNAR ACCOUNTS",
        }
    }
}

/// One painted entry of the account list: a section eyebrow or a row index into
/// the merged [`AccountSummary`] list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountDrawerItem {
    Section(AccountSection, usize),
    Row(usize),
}

/// Group merged rows into sections: an identity present in both stores appears
/// once, under the ojbs section (the merged row is the same account).
pub fn account_sections(accounts: &[AccountSummary]) -> Vec<(AccountSection, Vec<usize>)> {
    let mut ojbs = Vec::new();
    let mut lunar = Vec::new();
    for (index, summary) in accounts.iter().enumerate() {
        if summary.in_store {
            ojbs.push(index);
        } else {
            lunar.push(index);
        }
    }
    let mut sections = Vec::new();
    if !ojbs.is_empty() {
        sections.push((AccountSection::Ojbs, ojbs));
    }
    if !lunar.is_empty() {
        sections.push((AccountSection::Lunar, lunar));
    }
    sections
}

/// Flat paint list for the drawer: each section eyebrow followed by its rows.
pub fn account_drawer_items(accounts: &[AccountSummary]) -> Vec<AccountDrawerItem> {
    let mut items = Vec::new();
    for (section, indices) in account_sections(accounts) {
        items.push(AccountDrawerItem::Section(section, indices.len()));
        items.extend(indices.into_iter().map(AccountDrawerItem::Row));
    }
    items
}

/// First non-space character of the shown name, uppercased (avatar glyph).
pub fn account_glyph(summary: &AccountSummary) -> String {
    summary
        .display_name()
        .chars()
        .find(|c| !c.is_whitespace())
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_else(|| "?".to_string())
}

/// Row caption: rank and skin metadata, the identity short id, its stores and
/// whether a refresh is due. Never includes token material.
pub fn account_meta_line(summary: &AccountSummary) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(metadata) = &summary.metadata {
        let rank = metadata.rank_display_name().trim();
        if !rank.is_empty() && !rank.eq_ignore_ascii_case("none") {
            parts.push(format!("rank {rank}"));
        }
        if let Some(skin) = &metadata.skin {
            parts.push(format!("{} skin", skin.variant.label().to_ascii_lowercase()));
        }
        if metadata.cape.as_ref().is_some_and(|cape| !cape.url.trim().is_empty()) {
            parts.push("cape".to_string());
        }
    }
    let uuid = summary.uuid.trim();
    if uuid.is_empty() {
        if !summary.label.trim().is_empty() {
            parts.push(summary.label.clone());
        }
    } else {
        parts.push(uuid.chars().take(8).collect());
    }
    parts.push(match (summary.in_store, summary.in_lunar) {
        (true, true) => "ojbs + Lunar".to_string(),
        (false, true) => "Lunar".to_string(),
        _ => "ojbs".to_string(),
    });
    if summary.needs_refresh {
        parts.push("refresh due".to_string());
    }
    parts.join(" · ")
}

/// ` (n warning(s): first)` suffix for import reports.
fn warning_suffix(warnings: &[String]) -> String {
    match warnings.first() {
        None => String::new(),
        Some(first) => format!(" ({} warning(s): {first})", warnings.len()),
    }
}

/// First free "New Profile [N]" name in the store (the store still validates the result).
fn next_profile_name(store: &ProfileStore) -> String {
    for n in 1..=profiles::MAX_PROFILES {
        let candidate = if n == 1 {
            "New Profile".to_string()
        } else {
            format!("New Profile {n}")
        };
        if !store
            .entries()
            .iter()
            .any(|entry| entry.name.eq_ignore_ascii_case(&candidate))
        {
            return candidate;
        }
    }
    "New Profile".to_string()
}

/// Latency bar colour: green when fast, gold in the middle, red when slow.
fn latency_color(bars: u8) -> COLORREF {
    match bars {
        5 | 4 => theme::SUCCESS,
        3 => theme::WARNING,
        2 => theme::WARNING,
        _ => theme::DANGER,
    }
}

fn tone_color(tone: Tone) -> COLORREF {
    match tone {
        Tone::Idle | Tone::Ok => theme::SUCCESS,
        Tone::Info => theme::ACCENT,
        Tone::Warn => theme::WARNING,
        Tone::Error => theme::DANGER,
    }
}

fn tone_from_update(level: UpdateLevel) -> Tone {
    match level {
        UpdateLevel::Ok => Tone::Ok,
        UpdateLevel::Info => Tone::Info,
        UpdateLevel::Warn => Tone::Warn,
        UpdateLevel::Error => Tone::Error,
    }
}

fn stage_blurb(stage: Stage) -> &'static str {
    match stage {
        Stage::Account => "resolving account",
        Stage::Libraries => "resolving libraries",
        Stage::Natives => "extracting natives",
        Stage::Assets => "checking assets",
        Stage::Java => "checking Java 8 runtime",
        Stage::Plan => "assembling launch command",
        Stage::Spawn => "starting the JVM",
    }
}

fn progress_text(stage: Stage, done: u64, total: u64) -> String {
    let done_c = done.min(total);
    let verb = if stage == Stage::Assets {
        "checked"
    } else {
        "done"
    };
    format!(
        "{} — {done_c} / {total} {verb} ({}%)",
        stage.label(),
        done_c * 100 / total
    )
}

fn stage_status_line(stage: Stage, progress: Option<(u64, u64)>) -> String {
    match progress {
        Some((done, total)) if total > 0 => progress_text(stage, done, total),
        _ => format!("{} — {}", stage.label(), stage_blurb(stage)),
    }
}

fn short_java(java: &str) -> &str {
    java.rsplit(['\\', '/'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(java)
}

fn format_mmss(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// Placeholder shown when a text field is empty.
fn field_placeholder(field: Field) -> &'static str {
    match field {
        Field::OfflineName => "Player",
        Field::ServerName => "Hypixel",
        Field::ServerAddress => "mc.hypixel.net",
        Field::ServerPort => "25565",
        Field::ServerNote => "Hypixel Network",
        Field::ServerSearch => "Search servers…",
        Field::ExtraJvmArgs => r#"-XX:+UseG1GC -Dfoo="bar baz""#,
        Field::ProfileName => "Profile name",
        Field::ProfileSettingKey => "e.g. FPS.enabled",
        Field::ProfileSettingValue => "true",
        Field::SettingsSearch => "Search settings…",
        Field::GameDir => r"C:\Users\you\AppData\Roaming\.minecraft",
        Field::JavaPath => r"C:\Program Files\Java\jre1.8.0_xxx\bin\java.exe",
        Field::UpdateChannel => "stable",
        Field::LogSearch => "Search logs…",
        Field::ProfileExtraJvmArgs => "-Dprofile=1",
        Field::LunarImportSource => r"C:\Users\you\.lunarclient",
    }
}

fn lunar_summary(found: bool, lunar: &LunarLauncherSettings, path: &std::path::Path) -> String {
    if !found {
        return format!(
            "Lunar launcher.json not found at {} — using built-in defaults (2048 MB).",
            path.display()
        );
    }
    let mem = lunar
        .allocated_memory_mb
        .map(|mb| format!("{mb} MB"))
        .unwrap_or_else(|| "unset".to_string());
    let dir = lunar
        .game_directory
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "unset".to_string());
    format!("Lunar defaults (read-only): allocatedMemory {mem}  ·  gameDirectory {dir}")
}

/// Lunar nav glyph for a screen, when the extracted assets are next to the app.
fn nav_asset(screen: Screen) -> Option<&'static RgbaImage> {
    let ui = lunar_assets::ui();
    match screen {
        Screen::Home => ui.nav_home.as_ref(),
        Screen::Profiles => ui.nav_profiles.as_ref(),
        Screen::Servers => ui.nav_servers.as_ref(),
        Screen::Logs => ui.nav_logs.as_ref(),
        Screen::Settings => ui.nav_settings.as_ref(),
    }
}

/// Small geometric rail glyphs, drawn inside `r` (16 DIP square) with `color`.
fn paint_nav_icon(r: &mut Renderer, screen: Screen, rect: Rect, color: COLORREF) {
    let m = r.metrics();
    let t = m.px(2).max(1);
    let x = rect.x;
    let y = rect.y;
    let w = rect.w;
    let h = rect.h;
    match screen {
        Screen::Home => {
            // Outline body + inner door.
            r.stroke_round_rect(rect, m.px(4), color, t);
            let inset = m.px(5);
            r.fill_round_rect(
                Rect::new(x + inset, y + inset + m.px(2), w - inset * 2, h - inset * 2 - m.px(2)),
                m.px(2),
                color,
            );
        }
        Screen::Profiles => {
            // Three list bars with a leading dot on the first.
            let bar_h = t.max(m.px(2));
            let rows = [0.28, 0.5, 0.74];
            for (i, frac) in rows.iter().enumerate() {
                let by = y + (h as f32 * frac) as i32 - bar_h / 2;
                let start = if i == 0 { x + m.px(5) } else { x };
                if i == 0 {
                    r.fill_circle(x + m.px(2), by + bar_h / 2, m.px(2).max(1), color);
                }
                r.fill_round_rect(
                    Rect::new(start, by, (x + w - start).max(0), bar_h),
                    bar_h / 2,
                    color,
                );
            }
        }
        Screen::Servers => {
            // Two stacked server slabs.
            let slab_h = m.px(6);
            let gap = m.px(2);
            for i in 0..2 {
                let sy = y + i * (slab_h + gap) + m.px(1);
                let slab = Rect::new(x, sy, w, slab_h);
                r.stroke_round_rect(slab, m.px(2), color, 1);
                r.fill_circle(x + m.px(4), sy + slab_h / 2, m.px(2).max(1), color);
            }
        }
        Screen::Logs => {
            // Bullet + line rows.
            let bar_h = t.max(m.px(2));
            for i in 0..3 {
                let cy = y + m.px(2) + i * ((h - m.px(4)) / 2);
                r.fill_circle(x + m.px(2), cy, m.px(2).max(1), color);
                r.fill_round_rect(
                    Rect::new(x + m.px(6), cy - bar_h / 2, (w - m.px(6)).max(0), bar_h),
                    bar_h / 2,
                    color,
                );
            }
        }
        Screen::Settings => {
            // Ring with a hub.
            let cx = x + w / 2;
            let cy = y + h / 2;
            let rad = w.min(h) / 2;
            r.stroke_circle(cx, cy, rad - t.max(1) / 2, color, t);
            r.fill_circle(cx, cy, m.px(3).max(1), color);
        }
    }
}

/// Glyph for a rail entry that has no extracted Lunar asset (the dimmed ones).
fn paint_entry_glyph(r: &mut Renderer, entry: RailEntry, rect: Rect, color: COLORREF) {
    let m = r.metrics();
    let t = m.px(1).max(1);
    let cx = rect.x + rect.w / 2;
    let cy = rect.y + rect.h / 2;
    let s = (rect.w.min(rect.h) / 2 - m.px(1)).max(2);
    match entry {
        RailEntry::Explore => {
            // Compass ring with a needle.
            r.stroke_circle(cx, cy, s, color, t);
            r.line(cx - s / 2, cy + s / 2, cx + s / 2, cy - s / 2, color);
            r.fill_circle(cx, cy, t, color);
        }
        RailEntry::Satellite => {
            // Orbit ring around a core.
            r.stroke_circle(cx, cy, s, color, t);
            r.fill_circle(cx, cy, (s / 3).max(1), color);
            r.fill_circle(cx + s, cy - s, t.max(1), color);
        }
        RailEntry::News => {
            // Page with two text rules.
            let page = Rect::new(cx - s, cy - s, s * 2, s * 2);
            r.stroke_round_rect(page, m.px(2), color, t);
            r.line(
                page.x + m.px(3),
                page.y + m.px(4),
                page.right() - m.px(3),
                page.y + m.px(4),
                color,
            );
            r.line(
                page.x + m.px(3),
                page.y + m.px(8),
                page.right() - m.px(6),
                page.y + m.px(8),
                color,
            );
        }
        RailEntry::Store => {
            // Shopping bag with a handle.
            let bag = Rect::new(cx - s, cy - s / 2, s * 2, s + s / 2);
            r.stroke_round_rect(bag, m.px(2), color, t);
            r.line(cx - s / 2, bag.y, cx - s / 2, bag.y - m.px(3), color);
            r.line(cx + s / 2, bag.y, cx + s / 2, bag.y - m.px(3), color);
            r.line(cx - s / 2, bag.y - m.px(3), cx + s / 2, bag.y - m.px(3), color);
        }
        _ => r.fill_circle(cx, cy, (s / 2).max(1), color),
    }
}

/// Four-line rectangle outline (used by the caption glyphs).
fn stroke_rect(r: &mut Renderer, rect: Rect, color: COLORREF) {
    r.line(rect.x, rect.y, rect.right() - 1, rect.y, color);
    r.line(rect.x, rect.bottom() - 1, rect.right() - 1, rect.bottom() - 1, color);
    r.line(rect.x, rect.y, rect.x, rect.bottom() - 1, color);
    r.line(rect.right() - 1, rect.y, rect.right() - 1, rect.bottom() - 1, color);
}

/// Hero art: the extracted Lunar splash, or the first panorama face when only that exists.
/// Decoded once per process; a missing asset folder simply leaves the vector teal fill.
fn home_backdrop() -> Option<&'static RgbaImage> {    let ui = lunar_assets::ui();
    if let Some(splash) = ui.splash.as_ref() {
        return Some(splash);
    }
    static PANORAMA: OnceLock<Option<RgbaImage>> = OnceLock::new();
    PANORAMA
        .get_or_init(|| {
            let root = lunar_assets::root()?;
            lunar_assets::load_image(&root.join("backgrounds").join("panorama_0.png")).ok()
        })
        .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::config::{ConfigPaths, GuiConfig};
    use ojbs_accounts::account_manager::AccountMetadata;
    use ojbs_accounts::lunar_api::Rank;
    use ojbs_accounts::skins::SkinVariant;
    use std::path::Path;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(tag: &str) -> Self {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-gui-app-{}-{}-{}",
                std::process::id(),
                tag,
                n
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn test_paths(root: &Path) -> ConfigPaths {
        let lunar_dir = root.join("lunar");
        ConfigPaths {
            own: root.join("appdata").join("ojbs").join("launcher.json"),
            data_dir: root.join("appdata").join("ojbs"),
            logs_dir: root.join("appdata").join("ojbs").join("logs"),
            lunar_settings: crate::profile::launcher_settings_path(&lunar_dir),
            lunar_dir,
        }
    }

    fn write_lunar(paths: &ConfigPaths, memory: u32, game_dir: &str) {
        let settings = paths.lunar_settings.parent().unwrap();
        std::fs::create_dir_all(settings).unwrap();
        let doc = serde_json::json!({
            "settings": { "allocatedMemory": memory, "gameDirectory": game_dir }
        });
        std::fs::write(&paths.lunar_settings, serde_json::to_vec(&doc).unwrap()).unwrap();
    }

    #[test]
    fn screen_metadata_is_complete() {
        assert_eq!(Screen::TOP.len(), 4);
        assert_eq!(Screen::TOP[0], Screen::Home);
        for s in [Screen::Home, Screen::Profiles, Screen::Servers, Screen::Logs, Screen::Settings] {
            assert!(!s.label().is_empty());
            assert!(!s.subtitle().is_empty());
        }
        assert_eq!(Field::OfflineName.next(), Field::OfflineName);
        assert_eq!(Field::ServerName.next(), Field::ServerAddress);
        assert_eq!(Field::ServerAddress.next(), Field::ServerPort);
        assert_eq!(Field::ServerPort.next(), Field::ServerNote);
        assert_eq!(Field::ServerNote.next(), Field::ServerName);
        assert_eq!(Field::OfflineName.max_len(), 16);
    }

    #[test]
    fn every_screen_has_a_lunar_nav_asset() {
        for screen in [Screen::Home, Screen::Profiles, Screen::Servers, Screen::Logs, Screen::Settings] {
            assert!(nav_asset(screen).is_some(), "{screen:?} has no nav glyph");
        }
    }

    #[test]
    fn rail_entries_map_to_pages_and_dim_the_missing_ones() {
        assert_eq!(RailEntry::ALL.len(), RailEntry::COUNT);
        assert_eq!(RailEntry::Launchpad.screen(), Some(Screen::Home));
        assert_eq!(RailEntry::Versions.screen(), Some(Screen::Profiles));
        assert_eq!(RailEntry::Servers.screen(), Some(Screen::Servers));
        assert_eq!(RailEntry::Logs.screen(), Some(Screen::Logs));
        assert_eq!(RailEntry::Settings.screen(), Some(Screen::Settings));
        for entry in [
            RailEntry::Explore,
            RailEntry::Satellite,
            RailEntry::News,
            RailEntry::Store,
        ] {
            assert_eq!(entry.screen(), None, "{entry:?} has no page yet");
            assert!(!entry.available());
            assert!(entry.tooltip().unwrap().contains("available in this build"));
        }
        for entry in RailEntry::ALL {
            if entry.available() {
                assert!(entry.tooltip().is_none(), "{entry:?} is available, no tooltip");
            }
            assert!(!entry.label().is_empty());
        }
        // Every page we have is reachable from the rail.
        for screen in [
            Screen::Home,
            Screen::Profiles,
            Screen::Servers,
            Screen::Logs,
            Screen::Settings,
        ] {
            assert!(RailEntry::ALL.iter().any(|e| e.screen() == Some(screen)));
        }
    }

    #[test]
    fn rail_hit_mapping_is_rect_exact_with_gaps_dead() {
        let m = Metrics::new(96);
        let bar = Rect::new(0, 0, 1300, 40);
        let origin = 140;
        for (index, entry) in RailEntry::ALL.iter().enumerate() {
            let rect = rail_chip_rect(bar, m, origin, index);
            assert_eq!((rect.w, rect.h), (RAIL_CHIP, RAIL_CHIP));
            assert_eq!(rect.y, (40 - RAIL_CHIP) / 2);
            assert_eq!(
                rail_entry_at(rect.x + rect.w / 2, rect.y + rect.h / 2, bar, m, origin),
                Some(*entry)
            );
            assert_eq!(rail_entry_at(rect.x, rect.y, bar, m, origin), Some(*entry));
        }
        // The 4 px gap between chips hits nothing.
        let first = rail_chip_rect(bar, m, origin, 0);
        let second = rail_chip_rect(bar, m, origin, 1);
        assert_eq!(second.x - first.right(), RAIL_CHIP_GAP);
        assert_eq!(rail_entry_at(first.right(), first.y + 1, bar, m, origin), None);
        // Left of the rail and below it hit nothing.
        assert_eq!(rail_entry_at(origin - 1, first.y, bar, m, origin), None);
        assert_eq!(rail_entry_at(first.x, bar.bottom(), bar, m, origin), None);
    }

    #[test]
    fn topbar_layout_pins_caption_buttons_inbox_and_account_chip() {
        let m = Metrics::new(96);
        let bar = Rect::new(0, 0, 1300, 40);
        let l = topbar_layout(bar, m, 120, 160);
        assert_eq!(l.close, Rect::new(1300 - 46, 0, 46, 40));
        assert_eq!(l.maximize.right(), l.close.x);
        assert_eq!(l.minimize.right(), l.maximize.x);
        assert_eq!(l.inbox.right() + 8, l.minimize.x);
        assert_eq!(l.account.right() + 10, l.inbox.x);
        assert_eq!((l.account.h, l.inbox.h), (32, 28));
        assert_eq!(l.rail_origin, 120 + RAIL_BRAND_GAP);
        for chip in l.chips {
            assert!(chip.x >= l.rail_origin);
            assert!(chip.right() <= l.account.x, "rail clears the account chip");
            assert!(chip.y >= bar.y && chip.bottom() <= bar.bottom());
        }
        for pair in l.chips.windows(2) {
            assert!(pair[0].right() < pair[1].x, "chips keep their gap");
        }
        let controls = l.controls();
        assert_eq!(
            controls.map(|(control, _)| control),
            WindowControl::ALL
        );
        assert_eq!(controls[2].1, l.close);
        // At the minimum window width the rail still clears a long account label.
        let narrow = topbar_layout(Rect::new(0, 0, 940, 40), m, 150, 270);
        assert!(narrow.chips[RailEntry::COUNT - 1].right() <= narrow.account.x);
    }

    #[test]
    fn topbar_layout_scales_with_dpi() {
        let m = Metrics::new(144);
        let bar = Rect::new(0, 0, 1950, 60);
        let l = topbar_layout(bar, m, 200, 240);
        assert_eq!(l.close.w, m.px(theme::WINDOW_CONTROL_W));
        assert_eq!(l.close.h, 60);
        assert_eq!(l.chips[0].w, m.px(RAIL_CHIP));
        assert_eq!(l.account.h, m.px(32));
    }

    #[test]
    fn shell_paint_registers_rail_account_inbox_and_caption_actions() {
        fn has(app: &App, f: impl Fn(&Action) -> bool) -> bool {
            app.hits.iter().any(|h| f(&h.action))
        }
        let (_root, _paths, mut app) = fresh_app("shell");
        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        app.paint(&mut r, 1120, 720);
        assert!(has(&app, |a| *a == Action::Nav(Screen::Home)));
        assert!(has(&app, |a| *a == Action::Nav(Screen::Profiles)));
        assert!(has(&app, |a| *a == Action::Nav(Screen::Servers)));
        assert!(has(&app, |a| *a == Action::RailUnavailable(RailEntry::Explore)));
        assert!(has(&app, |a| *a == Action::AccountChip));
        assert!(has(&app, |a| *a == Action::ToggleInbox));
        for control in WindowControl::ALL {
            assert!(has(&app, |a| *a == Action::Window(control)));
        }
        // Caption buttons queue a window command instead of touching Win32 here.
        app.perform(Action::Window(WindowControl::Maximize));
        assert!(app
            .take_external()
            .contains(&External::Window(WindowControl::Maximize)));
        // Inbox placeholder toggles; Escape closes it.
        app.perform(Action::ToggleInbox);
        assert!(app.inbox_open);
        app.paint(&mut r, 1120, 720);
        assert!(app.on_key_down(0x1B));
        assert!(!app.inbox_open);
    }

    #[test]
    fn step_memory_clamps_and_steps() {
        assert_eq!(step_memory(3072, 512), 3584);
        assert_eq!(step_memory(3072, -512), 2560);
        assert_eq!(step_memory(MEMORY_MIN_MB, -512), MEMORY_MIN_MB);
        assert_eq!(step_memory(MEMORY_MAX_MB, 512), MEMORY_MAX_MB);
        assert_eq!(step_memory(MEMORY_MIN_MB, 0), MEMORY_MIN_MB);
        // The grid snaps odd values onto a stepper position.
        assert_eq!(step_memory(3300, 512), 3584);
        assert_eq!(step_clamped(100, 0, 320, 3840, 10), 320);
        assert_eq!(step_clamped(1280, 10, 320, 3840, 10), 1290);
        assert_eq!(step_clamped(3840, 10, 320, 3840, 10), 3840);
    }

    #[test]
    fn accounts_scroll_clamps_and_wheel_moves_by_notches() {
        assert_eq!(clamp_scroll(0, 8, 4), 0);
        assert_eq!(clamp_scroll(3, 8, 4), 3);
        assert_eq!(clamp_scroll(99, 8, 4), 4);
        assert_eq!(clamp_scroll(5, 3, 4), 0, "everything fits -> no scroll");
        assert_eq!(clamp_scroll(2, 0, 0), 0);

        let (_root, _paths, mut app) = fresh_app("scroll");
        assert!(!app.on_mouse_wheel(-120), "drawer closed ignores the wheel");
        app.perform(Action::AccountChip);
        app.accounts_scroll_max = ACCOUNTS_SCROLL_STEP * 3;
        assert!(app.on_mouse_wheel(-120), "one notch down");
        assert_eq!(app.accounts_scroll, ACCOUNTS_SCROLL_STEP);
        assert!(app.on_mouse_wheel(-240), "two notches down");
        assert_eq!(app.accounts_scroll, ACCOUNTS_SCROLL_STEP * 3);
        assert!(!app.on_mouse_wheel(-120), "clamped at the bottom");
        assert_eq!(app.accounts_scroll, ACCOUNTS_SCROLL_STEP * 3);
        assert!(app.on_mouse_wheel(120), "one notch up");
        assert_eq!(app.accounts_scroll, ACCOUNTS_SCROLL_STEP * 2);
        assert!(!app.on_mouse_wheel(60), "partial deltas are ignored");
        app.perform(Action::CloseDrawer);
        assert_eq!(app.accounts_scroll, 0, "closing resets the offset");
    }

    #[test]
    fn app_starts_on_home_with_lunar_defaults_and_nav_switches() {
        let root = TempRoot::new("nav");
        let paths = test_paths(&root.0);
        write_lunar(&paths, 3072, r"C:\mc");
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(app.config.memory_mb, None, "heap follows Lunar until stepped");
        assert_eq!(app.effective_memory_mb(), 3072);
        assert_eq!(app.status_tone, Tone::Idle);
        assert!(!paths.own.exists());

        app.perform(Action::Nav(Screen::Profiles));
        assert_eq!(app.screen, Screen::Profiles);
        app.perform(Action::GoSettings);
        assert_eq!(app.screen, Screen::Settings);
        app.perform(Action::Nav(Screen::Logs));
        assert_eq!(app.screen, Screen::Logs);
    }

    #[test]
    fn memory_stepper_persists_own_config_only() {
        let root = TempRoot::new("mem");
        let paths = test_paths(&root.0);
        write_lunar(&paths, 3072, r"C:\mc");
        let lunar_before = std::fs::read(&paths.lunar_settings).unwrap();
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        app.perform(Action::MemoryUp);
        assert_eq!(app.config.memory_mb, Some(3584));
        assert_eq!(app.status_tone, Tone::Ok);
        assert!(paths.own.is_file());
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.memory_mb, Some(3584));
        assert_eq!(saved.game_dir, r"C:\mc");

        app.perform(Action::MemoryDown);
        app.perform(Action::MemoryDown);
        assert_eq!(app.config.memory_mb, Some(2560));
        assert_eq!(
            GuiConfig::load(&paths.own, &paths.lunar_settings).memory_mb,
            Some(2560)
        );
        assert_eq!(
            std::fs::read(&paths.lunar_settings).unwrap(),
            lunar_before,
            "Lunar launcher.json is read-only"
        );
    }

    #[test]
    fn launch_option_controls_step_clamp_and_persist() {
        let (_root, paths, mut app) = fresh_app("launch-options");
        // Resolution starts unset, so the steppers start from the game defaults.
        app.perform(Action::ResolutionWidthUp);
        assert_eq!(app.config.resolution.width, 1290);
        app.perform(Action::ResolutionHeightDown);
        assert_eq!(app.config.resolution.height, 710);
        app.perform(Action::ToggleFullscreen);
        assert!(app.config.resolution.fullscreen);
        app.perform(Action::ToggleIsolateVersions);
        assert!(app.config.isolate_versions);
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.resolution.width, 1290);
        assert_eq!(saved.resolution.height, 710);
        assert!(saved.resolution.fullscreen);
        assert!(saved.isolate_versions);

        // Both ends clamp instead of wrapping.
        app.config.resolution.width = GAME_WIDTH_MAX;
        app.perform(Action::ResolutionWidthUp);
        assert_eq!(app.config.resolution.width, GAME_WIDTH_MAX);
        app.config.resolution.height = GAME_HEIGHT_MIN;
        app.perform(Action::ResolutionHeightDown);
        assert_eq!(app.config.resolution.height, GAME_HEIGHT_MIN);
    }

    #[test]
    fn settings_search_matches_names_descriptions_and_keywords() {
        fn names(query: &str) -> Vec<&'static str> {
            SETTINGS_ROWS
                .iter()
                .filter(|spec| settings_match(query, spec))
                .map(|spec| spec.name)
                .collect()
        }
        assert_eq!(names("").len(), SETTINGS_ROWS.len());
        assert_eq!(names("   ").len(), SETTINGS_ROWS.len(), "blank query shows all");
        assert!(names("java").contains(&"Java executable"));
        assert!(names("jre").contains(&"Java runtime store"), "keyword match");
        assert!(names("heap").contains(&"Allocated memory"), "memory keyword");
        assert!(names("window").contains(&"Game resolution"));
        assert!(names("tray").contains(&"Hide to tray"));
        assert!(names("zzz-nothing").is_empty());
        // Multi-token searches are AND: every token must appear somewhere.
        assert!(names("low latency vsync").contains(&"VSync"));
        assert!(!names("low latency game directory").contains(&"Game directory"));

        assert!(SETTINGS_ROWS
            .iter()
            .all(|spec| !spec.section.is_empty() && !spec.name.is_empty() && !spec.description.is_empty()));
        // Section headers count once each in the painted height.
        let all: Vec<&SettingSpec> = SETTINGS_ROWS.iter().collect();
        let sections: std::collections::BTreeSet<&str> =
            SETTINGS_ROWS.iter().map(|spec| spec.section).collect();
        assert_eq!(
            settings_content_height(&all, 56, 30),
            SETTINGS_ROWS.len() as i32 * 56 + sections.len() as i32 * 30
        );
        assert_eq!(settings_content_height(&[], 56, 30), 0);
    }

    #[test]
    fn settings_breadth_actions_dispatch_and_persist() {
        let (_root, paths, mut app) = fresh_app("settings-breadth");
        app.perform(Action::MemoryPreset(4096));
        assert_eq!(app.config.memory_mb, Some(4096));
        app.perform(Action::ResolutionPreset(1920, 1080));
        assert_eq!(
            (app.config.resolution.width, app.config.resolution.height),
            (1920, 1080)
        );
        app.perform(Action::LowLatencyToggle(LowLatencyField::Enabled));
        assert!(app.config.low_latency.enabled);
        app.perform(Action::LowLatencyToggle(LowLatencyField::Vsync));
        assert!(app.config.low_latency.vsync);
        app.perform(Action::LowLatencyFpsUp);
        assert_eq!(app.config.low_latency.fps_cap, 60);
        app.perform(Action::LowLatencyPreRenderUp);
        assert_eq!(app.config.low_latency.pre_rendered_frames, 2);
        app.perform(Action::ToggleHideToTray);
        assert!(!app.config.hide_to_tray);
        app.perform(Action::ToggleAutoUpdate);
        assert!(!app.config.auto_update);
        app.perform(Action::ToggleMirrorToLunar);
        assert!(app.config.mirror_to_lunar);
        app.perform(Action::ToggleJavaAutoDownload);
        assert!(!app.config.java.auto_download);
        app.perform(Action::CycleAssetsMode);
        assert_eq!(app.config.assets_mode, "lunar");
        app.perform(Action::CycleAssetsMode);
        assert_eq!(app.config.assets_mode, "default");
        app.perform(Action::ToggleAfterLaunch);
        assert_eq!(app.config.after_launch, "minimize");
        app.perform(Action::ToggleAfterLaunch);
        assert_eq!(app.config.after_launch, "keep");
        app.perform(Action::ToggleAfterLaunch);
        assert_eq!(app.config.after_launch, "hide");

        // Typing in the search field snaps the list back to the top; the wheel scrolls it.
        app.settings_scroll = 400;
        app.perform(Action::FocusField(Field::SettingsSearch));
        app.on_char('a' as u32);
        assert_eq!(app.settings_scroll, 0);
        app.screen = Screen::Settings;
        app.settings_scroll_max = 400;
        assert!(app.on_mouse_wheel(-120));
        assert_eq!(app.settings_scroll, SETTINGS_SCROLL_STEP);
        assert!(app.on_mouse_wheel(120));
        assert_eq!(app.settings_scroll, 0);
        assert!(!app.on_mouse_wheel(120), "already at the top");
        app.perform(Action::ClearSettingsSearch);
        assert_eq!(app.settings_search, "");

        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.memory_mb, Some(4096));
        assert_eq!(saved.resolution.width, 1920);
        assert!(saved.low_latency.enabled && saved.low_latency.vsync);
        assert_eq!(saved.low_latency.fps_cap, 60);
        assert_eq!(saved.low_latency.pre_rendered_frames, 2);
        assert!(!saved.hide_to_tray);
        assert!(!saved.auto_update);
        assert!(saved.mirror_to_lunar);
        assert!(!saved.java.auto_download);
        assert_eq!(saved.assets_mode, "default");
        assert_eq!(saved.after_launch, "hide");
    }

    #[test]
    fn jvm_tuning_actions_dispatch_and_persist() {
        let (_root, paths, mut app) = fresh_app("jvm-tuning");
        for field in JvmTuningField::ALL {
            let before = field.get(&app.config.jvm_tuning);
            app.perform(Action::JvmTuningToggle(field));
            assert_eq!(
                field.get(&app.config.jvm_tuning),
                !before,
                "{}",
                field.label()
            );
            assert!(
                SETTINGS_ROWS
                    .iter()
                    .any(|spec| spec.control == SettingControl::JvmTuningToggle(field)),
                "{} has no Settings row",
                field.label()
            );
        }
        assert!(SETTINGS_ROWS
            .iter()
            .any(|spec| spec.control == SettingControl::JvmPauseStepper));
        assert!(SETTINGS_ROWS
            .iter()
            .any(|spec| spec.control == SettingControl::JvmCollectorCycle));

        app.perform(Action::JvmPauseUp);
        assert_eq!(
            app.config.jvm_tuning.max_gc_pause_millis,
            Some(crate::launch::GC_PAUSE_DEFAULT_MS + JVM_PAUSE_STEP)
        );
        app.perform(Action::JvmPauseDown);
        assert_eq!(
            app.config.jvm_tuning.max_gc_pause_millis,
            Some(crate::launch::GC_PAUSE_DEFAULT_MS)
        );
        // The stepper stops at the accepted range instead of wrapping.
        app.config.jvm_tuning.max_gc_pause_millis = Some(crate::launch::GC_PAUSE_MAX_MS);
        app.perform(Action::JvmPauseUp);
        assert_eq!(
            app.config.jvm_tuning.max_gc_pause_millis,
            Some(crate::launch::GC_PAUSE_MAX_MS)
        );

        app.perform(Action::JvmCollectorCycle);
        assert_eq!(app.config.jvm_tuning.collector, COLLECTOR_ZGC);
        app.perform(Action::JvmCollectorCycle);
        assert_eq!(app.config.jvm_tuning.collector, COLLECTOR_G1);

        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.jvm_tuning, app.config.jvm_tuning);
        for field in JvmTuningField::ALL {
            assert_eq!(
                field.get(&saved.jvm_tuning),
                field.get(&app.config.jvm_tuning),
                "{} did not persist",
                field.label()
            );
        }
    }

    #[test]
    fn optifine_actions_dispatch_and_persist() {
        let (_root, paths, mut app) = fresh_app("optifine-actions");
        for field in OptiFineField::ALL {
            let before = field.get(&app.config.optifine);
            app.perform(Action::OptiFineToggle(field));
            assert_eq!(
                field.get(&app.config.optifine),
                !before,
                "{}",
                field.label()
            );
            assert!(
                SETTINGS_ROWS
                    .iter()
                    .any(|spec| spec.control == SettingControl::OptiFineToggle(field)),
                "{} has no Settings row",
                field.label()
            );
        }
        app.perform(Action::OptiFineAaUp);
        assert_eq!(app.config.optifine.aa_level, 1);
        app.perform(Action::OptiFineAaDown);
        assert_eq!(app.config.optifine.aa_level, 0);
        app.perform(Action::OptiFineChunkUpdatesUp);
        assert_eq!(app.config.optifine.chunk_updates, 2);
        app.perform(Action::OptiFineMipmapsUp);
        assert_eq!(app.config.optifine.mipmap_levels, 5.min(OPTIFINE_MIPMAP_LEVELS_MAX));

        let reset_variants = [
            Action::OptiFineReset,
            Action::ResetOptiFine,
            Action::ResetOptiFineToLunar,
            Action::ResetOptiFineToLunarDefaults,
            Action::ResetOptiFineDefaults,
            Action::ResetOptiFineFromLunar,
        ];
        app.config.optifine.fast_render = false;
        app.config.optifine.aa_level = 7;
        for action in reset_variants {
            app.perform(action);
            assert!(app.config.optifine.fast_render);
            assert_eq!(app.config.optifine.aa_level, 0);
        }

        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.optifine, app.config.optifine);
    }

    #[test]
    fn detect_memory_uses_half_of_physical_when_available() {
        let (_root, _paths, mut app) = fresh_app("detect-memory");
        app.perform(Action::MemoryDetect);
        match launch_options::physical_memory_mb() {
            Some(phys) => {
                let expected = step_clamped(
                    (phys / 2).clamp(MEMORY_MIN_MB, MEMORY_MAX_MB),
                    0,
                    MEMORY_MIN_MB,
                    MEMORY_MAX_MB,
                    MEMORY_STEP_MB,
                );
                assert_eq!(app.config.memory_mb, Some(expected));
                assert_eq!(app.status_tone, Tone::Ok);
            }
            None => assert_eq!(app.status_tone, Tone::Warn),
        }
    }

    #[test]
    fn jvm_args_field_types_caps_persists_and_splits_quoted() {
        let (_root, paths, mut app) = fresh_app("jvm-args");
        app.perform(Action::FocusField(Field::ExtraJvmArgs));
        for ch in "-Dfoo=\"bar baz\" ".chars() {
            assert!(app.on_char(ch as u32));
        }
        assert_eq!(app.config.extra_jvm_args, "-Dfoo=\"bar baz\" ");
        assert!(app.on_key_down(0x0D), "Enter commits the field");
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.extra_jvm_args, "-Dfoo=\"bar baz\" ");
        assert_eq!(
            launch_options::split_jvm_args(&saved.extra_jvm_args),
            vec!["-Dfoo=bar baz"]
        );

        // The field caps at 512 characters.
        app.perform(Action::FocusField(Field::ExtraJvmArgs));
        app.config.extra_jvm_args.clear();
        for _ in 0..600 {
            app.on_char('a' as u32);
        }
        assert_eq!(app.config.extra_jvm_args.chars().count(), 512);
        // Blurring the field commits too.
        app.perform(Action::Nav(Screen::Home));
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.extra_jvm_args.chars().count(), 512);
    }

    #[test]
    fn profile_use_toggle_stores_an_override_and_it_wins_resolution() {
        let root = TempRoot::new("profile-options");
        let paths = test_paths(&root.0);
        let game = profiles::game_settings_dir(&paths.lunar_dir);
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(
            game.join("profile_manager.json"),
            serde_json::to_vec(&serde_json::json!([
                {"name": "Default", "displayName": "Default", "default": true, "active": true},
                {"name": "Arena PvP", "displayName": "Arena PvP"}
            ]))
            .unwrap(),
        )
        .unwrap();
        let mut app = App::new(GuiConfig::load(&paths.own, &paths.lunar_settings), paths.clone());
        app.config.memory_mb = Some(4096);
        app.config.resolution.width = 1600;
        app.config.resolution.height = 900;
        app.perform(Action::Nav(Screen::Profiles));
        app.perform(Action::SelectProfile(1));
        app.perform(Action::ToggleProfileOptions);
        assert!(app.selected_profile_override().is_some());
        assert_eq!(app.config.profile_name, "Arena PvP", "the override implies the profile");
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.profile_overrides["Arena PvP"].memory_mb, Some(4096));
        assert_eq!(saved.profile_overrides["Arena PvP"].width, Some(1600));
        assert_eq!(app.resolved_launch_options().memory_mb, 4096);

        // A later global change does not move the pinned profile override.
        app.config.memory_mb = Some(2048);
        assert_eq!(app.resolved_launch_options().memory_mb, 4096);

        // Toggling off deletes the entry; the global value applies again.
        app.perform(Action::ToggleProfileOptions);
        assert!(app.selected_profile_override().is_none());
        assert_eq!(app.resolved_launch_options().memory_mb, 2048);
        assert!(GuiConfig::load(&paths.own, &paths.lunar_settings)
            .profile_overrides
            .is_empty());
    }

    #[test]
    fn profile_override_editor_steps_and_persists() {
        let root = TempRoot::new("profile-editor");
        let paths = test_paths(&root.0);
        let game = profiles::game_settings_dir(&paths.lunar_dir);
        std::fs::create_dir_all(game.join("Default")).unwrap();
        std::fs::create_dir_all(game.join("Arena PvP")).unwrap();
        std::fs::write(
            game.join("profile_manager.json"),
            serde_json::to_vec(&serde_json::json!([
                {"name": "Default", "displayName": "Default", "default": true, "active": true},
                {"name": "Arena PvP", "displayName": "Arena PvP"}
            ]))
            .unwrap(),
        )
        .unwrap();
        let mut app = App::new(
            GuiConfig::load(&paths.own, &paths.lunar_settings),
            paths.clone(),
        );
        // With no profile selected the override actions are refused.
        app.selected_profile = None;
        app.perform(Action::ProfileMemoryUp);
        assert!(app.selected_profile_override().is_none());
        assert_eq!(app.status_tone, Tone::Warn);

        app.perform(Action::Nav(Screen::Profiles));
        app.perform(Action::SelectProfile(1));
        app.perform(Action::ToggleProfileOptions);
        assert!(app.selected_profile_override().is_some());
        assert!(app.profile_options_editor, "enabling opens the editor");
        let before = app.selected_profile_override().unwrap().memory_mb.unwrap();
        app.perform(Action::ProfileMemoryUp);
        assert_eq!(
            app.selected_profile_override().unwrap().memory_mb,
            Some(step_memory(before, MEMORY_STEP_MB as i32))
        );
        app.perform(Action::ProfileWidthUp);
        app.perform(Action::ProfileHeightUp);
        assert!(app.selected_profile_override().unwrap().width.is_some());
        assert!(app.selected_profile_override().unwrap().height.is_some());
        let fullscreen = app
            .selected_profile_override()
            .unwrap()
            .fullscreen
            .unwrap_or(false);
        app.perform(Action::ToggleProfileFullscreen);
        assert_eq!(
            app.selected_profile_override().unwrap().fullscreen,
            Some(!fullscreen)
        );

        // Extra args commit when the field loses focus.
        app.perform(Action::FocusField(Field::ProfileExtraJvmArgs));
        for ch in "-Dprofile=1".chars() {
            app.on_char(ch as u32);
        }
        app.perform(Action::Nav(Screen::Home));
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(
            saved.profile_overrides["Arena PvP"].extra_jvm_args.as_deref(),
            Some("-Dprofile=1")
        );
        assert_eq!(saved.profile_name, "Arena PvP");

        // Turning the override off removes the entry and closes the editor.
        app.perform(Action::Nav(Screen::Profiles));
        app.perform(Action::SelectProfile(1));
        app.perform(Action::ToggleProfileOptions);
        assert!(!app.profile_options_editor);
        assert!(GuiConfig::load(&paths.own, &paths.lunar_settings)
            .profile_overrides
            .is_empty());
    }

    #[test]
    fn play_passes_lunar_memory_and_unresolved_options_to_the_job() {
        let root = TempRoot::new("job-options");
        let paths = test_paths(&root.0);
        write_lunar(&paths, 3072, r"C:\mc");
        let mut app = App::new(GuiConfig::load(&paths.own, &paths.lunar_settings), paths.clone());
        app.config.resolution = crate::gui::config::ResolutionConfig {
            width: 1280,
            height: 720,
            fullscreen: true,
            apply: true,
        };
        app.config.extra_jvm_args = "-Dfoo=\"a b\"".to_string();
        app.perform(Action::Play);
        match app.take_external().as_slice() {
            [External::StartLaunch(job)] => {
                assert_eq!(job.lunar_memory_mb, Some(3072), "Lunar default rides along");
                assert_eq!(job.config.memory_mb, None, "global stays unresolved");
                assert_eq!(job.config.resolution.width, 1280);
                assert_eq!(job.config.extra_jvm_args, "-Dfoo=\"a b\"");
            }
            other => panic!("expected StartLaunch, got {other:?}"),
        }
    }

    #[test]
    fn reset_restores_lunar_defaults_and_saves() {
        let root = TempRoot::new("reset");
        let paths = test_paths(&root.0);
        write_lunar(&paths, 3072, r"C:\mc");
        let mut cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        cfg.memory_mb = Some(8192);
        cfg.game_dir = r"D:\other".to_string();
        let mut app = App::new(cfg, paths.clone());

        app.perform(Action::ResetFromLunar);
        assert_eq!(app.config.memory_mb, None, "reset goes back to following Lunar");
        assert_eq!(app.effective_memory_mb(), 3072);
        assert_eq!(app.config.game_dir, r"C:\mc");
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.memory_mb, None);
        assert_eq!(saved.game_dir, r"C:\mc");
    }

    #[test]
    fn placeholders_report_status_and_folders_queue_external_opens() {
        let root = TempRoot::new("ext");
        let paths = test_paths(&root.0);
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        app.perform(Action::OpenLogsFolder);
        assert!(paths.logs_dir.is_dir(), "logs folder created on demand");
        assert_eq!(
            app.take_external(),
            vec![External::OpenPath(paths.logs_dir.clone())]
        );
        assert!(app.take_external().is_empty());

        // Lunar folder missing -> error, nothing queued.
        app.perform(Action::OpenLunarFolder);
        assert_eq!(app.status_tone, Tone::Error);
        assert!(app.take_external().is_empty());

        // Lunar folder present (fixture) -> queued read-only open.
        write_lunar(&paths, 2048, r"C:\mc");
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        app.perform(Action::OpenLunarFolder);
        assert_eq!(
            app.take_external(),
            vec![External::OpenPath(paths.lunar_dir.clone())]
        );
    }

    #[test]
    fn config_paths_discover_keeps_lunar_paths_separate() {
        let paths = ConfigPaths::discover();
        assert_eq!(paths.own, paths.data_dir.join("launcher.json"));
        assert!(paths.own != paths.lunar_settings);
        assert!(paths.lunar_dir.ends_with(".lunarclient"));
        assert_eq!(paths.lunar_settings, paths.lunar_dir.join("settings").join("launcher.json"));
    }

    fn fresh_app(tag: &str) -> (TempRoot, ConfigPaths, App) {
        let root = TempRoot::new(tag);
        let paths = test_paths(&root.0);
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let app = App::new(cfg, paths.clone());
        (root, paths, app)
    }

    #[test]
    fn play_queues_launch_job_and_enters_preparing() {
        let (_root, paths, mut app) = fresh_app("play");
        app.config.memory_mb = Some(3072);
        app.perform(Action::Play);
        assert_eq!(app.status_title, "Preparing");
        assert_eq!(app.status_tone, Tone::Info);
        assert!(app.launch_is_busy());
        assert!(!app.can_play());
        assert!(app.needs_pulse_timer());
        assert!(!app.needs_clock_timer());
        assert!(matches!(
            app.launch,
            LaunchState::Preparing {
                stage: Stage::Account,
                progress: None,
                ..
            }
        ));
        let ops = app.take_external();
        assert_eq!(ops.len(), 1, "one StartLaunch op expected: {ops:?}");
        match &ops[0] {
            External::StartLaunch(job) => {
                assert_eq!(job.config.memory_mb, Some(3072));
                assert_eq!(job.paths.own, paths.own);
                assert_eq!(job.accounts_path, paths.lunar_dir.join("settings").join("game").join("accounts.json"));
                assert!(job.refresh_tokens);
                assert!(job.mc_root.ends_with(".minecraft"));
                assert!(job.extra_game_args.is_empty());
            }
            other => panic!("expected StartLaunch, got {other:?}"),
        }
        // A second Play while busy is ignored.
        app.perform(Action::Play);
        assert!(app.take_external().is_empty());
        assert_eq!(app.status_title, "Preparing");
    }

    #[test]
    fn worker_events_drive_preparing_launching_running_and_exited() {
        let (_root, _paths, mut app) = fresh_app("events");
        app.config.after_launch = "hide".to_string();
        app.perform(Action::Play);
        let _ = app.take_external();

        app.handle_worker_event(WorkerEvent::Log("[10:00:00] account: offline:Player (offline)".into()));
        assert!(matches!(
            app.launch,
            LaunchState::Preparing { stage: Stage::Account, .. }
        ));

        app.handle_worker_event(WorkerEvent::Stage(Stage::Libraries));
        app.handle_worker_event(WorkerEvent::Log("[10:00:01] assets: index 1.8 (400 objects) at C:\\mc\\assets".into()));
        assert!(matches!(
            app.launch,
            LaunchState::Preparing {
                stage: Stage::Assets,
                progress: Some((0, 400)),
                ..
            }
        ));
        assert!(app.needs_pulse_timer());
        assert_eq!(app.status_title, "Preparing");

        app.handle_worker_event(WorkerEvent::Log("[10:00:02] assets: 100/400 checked, 3 downloaded".into()));
        assert!(matches!(
            app.launch,
            LaunchState::Preparing {
                stage: Stage::Assets,
                progress: Some((100, 400)),
                ..
            }
        ));
        assert!(app.status.contains("100 / 400 checked (25%)"), "{}", app.status);
        assert_eq!(app.progress_caption(), "Assets — 100 / 400 checked (25%)");

        app.handle_worker_event(WorkerEvent::Log("[10:00:03] java: using bundled Java 8 at C:\\jre\\bin\\java.exe".into()));
        assert!(matches!(
            app.launch,
            LaunchState::Preparing { stage: Stage::Java, progress: None, .. }
        ));
        app.handle_worker_event(WorkerEvent::Log("[10:00:04] runtime: 3/120 entries, 2 files downloaded".into()));
        assert!(matches!(
            app.launch,
            LaunchState::Preparing { stage: Stage::Java, progress: Some((3, 120)), .. }
        ));
        assert_eq!(app.progress_caption(), "Java — 3 / 120 done (2%)");

        app.handle_worker_event(WorkerEvent::Stage(Stage::Plan));
        app.handle_worker_event(WorkerEvent::Stage(Stage::Spawn));
        app.handle_worker_event(WorkerEvent::Stage(Stage::Spawn)); // idempotent
        assert!(matches!(app.launch, LaunchState::Launching { .. }));
        assert_eq!(app.status_title, "Launching");
        assert!(app.needs_pulse_timer());

        app.handle_worker_event(WorkerEvent::Spawned {
            pid: 4242,
            java: "C:\\jre\\bin\\java.exe".to_string(),
        });
        assert!(matches!(
            app.launch,
            LaunchState::Running { pid: 4242, .. }
        ));
        assert_eq!(app.status_title, "Running");
        assert_eq!(app.status_tone, Tone::Ok);
        assert!(app.status.contains("java.exe"));
        assert!(!app.needs_pulse_timer());
        assert!(app.needs_clock_timer());
        assert_eq!(
            app.take_external(),
            vec![External::AfterLaunch(AfterLaunch::Hide)],
            "afterLaunch action fires once on Spawned"
        );

        app.handle_worker_event(WorkerEvent::GameLine {
            stream: Stream::Stdout,
            line: "Sound engine started".to_string(),
        });
        app.handle_worker_event(WorkerEvent::GameLine {
            stream: Stream::Stderr,
            line: "LWJGL warning".to_string(),
        });
        assert_eq!(app.filtered_logs().len(), app.logs.len());
        assert_eq!(app.last_line.as_deref(), Some("[game:err] LWJGL warning"));

        app.handle_worker_event(WorkerEvent::Exited {
            code: Some(0),
            secs: 12.5,
        });
        assert!(matches!(
            app.launch,
            LaunchState::Exited { code: Some(0), cancelled: false, .. }
        ));
        assert_eq!(app.status_title, "Exited");
        assert_eq!(app.status_tone, Tone::Idle);
        assert!(app.status.contains("12.5s"));
        assert!(app.can_play(), "Play again enabled after exit");
        assert!(!app.needs_clock_timer());

        // Play again queues a fresh job.
        app.perform(Action::Play);
        assert_eq!(app.take_external().len(), 1);
        assert!(matches!(app.launch, LaunchState::Preparing { stage: Stage::Account, .. }));
    }

    #[test]
    fn non_zero_exit_uses_warning_tone_and_after_launch_variants() {
        let (_root, _paths, mut app) = fresh_app("nz");
        app.config.after_launch = "keep".to_string();
        app.perform(Action::Play);
        let _ = app.take_external();
        app.handle_worker_event(WorkerEvent::Spawned { pid: 7, java: "java.exe".into() });
        assert!(app.take_external().is_empty(), "keep does not queue a window action");
        app.handle_worker_event(WorkerEvent::Exited { code: Some(1), secs: 0.4 });
        assert!(matches!(
            app.launch,
            LaunchState::Exited { code: Some(1), cancelled: false, .. }
        ));
        assert_eq!(app.status_tone, Tone::Warn);
        assert_eq!(app.status_title, "Exited");

        app.perform(Action::Play);
        let _ = app.take_external();
        app.config.after_launch = "MINIMIZE".to_string();
        app.handle_worker_event(WorkerEvent::Spawned { pid: 8, java: "java.exe".into() });
        assert_eq!(app.take_external(), vec![External::AfterLaunch(AfterLaunch::Minimize)]);

        assert_eq!(AfterLaunch::from_config("hide"), AfterLaunch::Hide);
        assert_eq!(AfterLaunch::from_config(" Minimize "), AfterLaunch::Minimize);
        assert_eq!(AfterLaunch::from_config("keep"), AfterLaunch::Keep);
        assert_eq!(AfterLaunch::from_config("bogus"), AfterLaunch::Keep);
    }

    #[test]
    fn after_launch_maps_hide_and_minimize_to_distinct_window_commands() {
        assert_eq!(AfterLaunch::Hide.window_command(), AfterLaunchCommand::Hide);
        assert_eq!(
            AfterLaunch::Minimize.window_command(),
            AfterLaunchCommand::Minimize
        );
        assert_eq!(AfterLaunch::Keep.window_command(), AfterLaunchCommand::Keep);
        assert_ne!(
            AfterLaunch::Hide.window_command(),
            AfterLaunch::Minimize.window_command(),
            "hide (tray) and minimize (taskbar) are different window states"
        );

        // The default config action is Hide, and a spawned game queues exactly that.
        let (_root, _paths, mut app) = fresh_app("hide-after");
        assert_eq!(app.config.after_launch, "hide");
        app.perform(Action::Play);
        let _ = app.take_external();
        app.handle_worker_event(WorkerEvent::Spawned {
            pid: 9,
            java: "javaw.exe".into(),
        });
        assert_eq!(
            app.take_external(),
            vec![External::AfterLaunch(AfterLaunch::Hide)]
        );
    }

    #[test]
    fn forwarded_deeplinks_apply_and_request_a_restore() {
        let (_root, _paths, mut app) = fresh_app("forward");
        app.screen = Screen::Logs;

        assert!(
            !app.apply_forwarded_links(&[]),
            "an empty batch must not touch the window"
        );
        assert_eq!(app.screen, Screen::Logs);

        let links = vec!["ojbs://play?server=mc.example.net:25566".to_string()];
        assert!(app.apply_forwarded_links(&links), "a forwarded link restores");
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(
            app.quickplay.as_ref().map(|server| server.label()),
            Some("mc.example.net:25566".to_string())
        );
        assert!(matches!(app.deeplink_notice, Some((Tone::Ok, _))));

        // An invalid forwarded link still deserves the restored window: the banner is
        // the feedback, and a hidden launcher would swallow it.
        app.screen = Screen::Logs;
        assert!(app.apply_forwarded_links(&["ojbs://nope".to_string()]));
        assert_eq!(app.screen, Screen::Home);
        assert!(matches!(app.deeplink_notice, Some((Tone::Error, _))));
    }

    #[test]
    fn failed_event_shows_failure_card_copy_info_and_retry() {
        let (_root, _paths, mut app) = fresh_app("fail");
        app.config.account.mode = "lunar".to_string();
        app.perform(Action::Play);
        let _ = app.take_external();
        app.handle_worker_event(WorkerEvent::Stage(Stage::Libraries));
        app.handle_worker_event(WorkerEvent::Log(
            "[10:00:01] request: version 1.8.9  heap 2048M".into(),
        ));
        app.handle_worker_event(WorkerEvent::Log(
            "[10:00:02] error: Libraries: missing: version manifest not found: C:\\mc\\versions\\1.8.9\\1.8.9.json".into(),
        ));
        app.handle_worker_event(WorkerEvent::Failed {
            stage: Stage::Libraries,
            message: "missing: version manifest not found: C:\\mc\\versions\\1.8.9\\1.8.9.json".into(),
        });
        match &app.launch {
            LaunchState::Failed { stage, message, tail } => {
                assert_eq!(*stage, Stage::Libraries);
                assert!(message.contains("version manifest not found"));
                assert_eq!(tail.len(), 2, "tail carries the last log lines");
                assert!(tail.last().unwrap().contains("error: Libraries:"));
            }
            other => panic!("expected Failed, got {other:?}"),
        }
        assert_eq!(app.status_title, "Failed");
        assert_eq!(app.status_tone, Tone::Error);
        assert!(app.status.contains("Libraries"));
        assert!(app.can_play());
        assert_eq!(app.state_pill().0, "FAILED");

        // Copy info queues clipboard text with stage/error/tail and never token material.
        app.perform(Action::CopyInfo);
        let ops = app.take_external();
        assert_eq!(ops.len(), 1);
        let text = match &ops[0] {
            External::CopyText(t) => t.clone(),
            other => panic!("expected CopyText, got {other:?}"),
        };
        assert!(text.contains("state: Failed"));
        assert!(text.contains("stage: Libraries"));
        assert!(text.contains("error: missing: version manifest not found"));
        assert!(text.contains("last 2 log lines:"));
        assert!(text.contains("account: lunar:active"));
        assert!(!text.to_ascii_lowercase().contains("accesstoken"));
        assert!(!text.to_ascii_lowercase().contains("access_token"));
        assert_eq!(app.status_title, "Failed", "copy keeps the failure status visible");
        assert_eq!(app.build_copy_info(), text);

        // Retry starts a fresh launch.
        app.perform(Action::Play);
        let ops = app.take_external();
        assert!(matches!(ops.as_slice(), [External::StartLaunch(_)]));
        assert!(matches!(app.launch, LaunchState::Preparing { stage: Stage::Account, .. }));
    }

    #[test]
    fn cancel_preparing_and_running_transitions() {
        let (_root, _paths, mut app) = fresh_app("cancel");
        app.perform(Action::Play);
        let _ = app.take_external();
        app.perform(Action::CancelLaunch);
        assert!(app.cancel_requested);
        assert_eq!(app.status_title, "Cancelling");
        assert_eq!(app.status_tone, Tone::Warn);
        app.handle_worker_event(WorkerEvent::Cancelled { stage: Stage::Libraries });
        assert!(matches!(
            app.launch,
            LaunchState::Exited { cancelled: true, code: None, .. }
        ));
        assert_eq!(app.status_title, "Stopped");
        assert_eq!(app.status_tone, Tone::Info);
        assert!(app.can_play());

        // Running -> Stop -> Exiting -> Exited(cancelled) never shows an error tone.
        app.perform(Action::Play);
        let _ = app.take_external();
        app.handle_worker_event(WorkerEvent::Spawned { pid: 99, java: "java.exe".into() });
        let _ = app.take_external();
        app.perform(Action::CancelLaunch);
        assert!(matches!(app.launch, LaunchState::Exiting { pid: 99, .. }));
        assert_eq!(app.status_title, "Cancelling");
        app.handle_worker_event(WorkerEvent::Exited { code: Some(1), secs: 1.0 });
        assert!(matches!(
            app.launch,
            LaunchState::Exited { cancelled: true, code: Some(1), .. }
        ));
        assert_eq!(app.status_title, "Stopped");
        assert_eq!(app.status_tone, Tone::Info);
    }

    #[test]
    fn log_buffer_is_bounded_and_filterable() {
        let (_root, _paths, mut app) = fresh_app("logs");
        app.perform(Action::Play);
        let _ = app.take_external();
        for i in 0..(LOG_CAP + 25) {
            app.handle_worker_event(WorkerEvent::GameLine {
                stream: Stream::Stdout,
                line: format!("game line {i}"),
            });
        }
        assert_eq!(app.logs.len(), LOG_CAP);
        assert!(app.logs.front().unwrap().text.contains(&format!("game line {}", 25)));
        assert!(app.logs.back().unwrap().text.contains(&format!("game line {}", LOG_CAP + 24)));

        app.handle_worker_event(WorkerEvent::Log("[10:00:00] launcher line".into()));
        assert_eq!(app.logs.len(), LOG_CAP, "launcher lines share the same cap");
        app.handle_worker_event(WorkerEvent::GameLine {
            stream: Stream::Stderr,
            line: "stderr line".into(),
        });

        app.perform(Action::LogFilter(LogFilter::Game));
        assert_eq!(app.log_filter, LogFilter::Game);
        let game = app.filtered_logs();
        assert_eq!(game.len(), LOG_CAP - 1, "one launcher line pushed out one game line");
        assert!(game.iter().all(|e| e.kind != LogKind::Launcher));

        app.perform(Action::LogFilter(LogFilter::Launcher));
        let launcher = app.filtered_logs();
        assert_eq!(launcher.len(), 1);
        assert!(launcher[0].text.contains("launcher line"));

        app.perform(Action::LogFilter(LogFilter::All));
        assert_eq!(app.filtered_logs().len(), LOG_CAP);
    }

    #[test]
    fn log_search_filters_substring_and_regex() {
        let (_root, _paths, mut app) = fresh_app("log-search");
        app.push_log(LogKind::Launcher, "[10:00:00] assets: 100/400 checked".into());
        app.push_log(LogKind::GameOut, "[game] Sound engine started".into());
        app.push_log(LogKind::GameErr, "[game:err] LWJGL warning".into());

        app.config.log_search = "ASSETS".into();
        assert_eq!(app.filtered_logs().len(), 1, "substring is case-insensitive");
        app.log_filter = LogFilter::Game;
        assert_eq!(app.filtered_logs().len(), 0, "the source chip still applies");
        app.log_filter = LogFilter::All;

        app.config.log_search = r"^\[game.*started$".into();
        app.config.log_regex = true;
        assert_eq!(app.filtered_logs().len(), 1);
        app.config.log_search = "warning$".into();
        assert_eq!(app.filtered_logs().len(), 1);
        app.config.log_search = "nothing-matches".into();
        assert!(app.filtered_logs().is_empty());
        app.config.log_search.clear();
        assert_eq!(app.filtered_logs().len(), 3, "empty search keeps everything");
    }

    #[test]
    fn log_pattern_supports_literals_wildcards_stars_and_anchors() {
        assert!(LogPattern::parse("assets").matches("[10:00:00] assets: 100/400 checked"));
        assert!(!LogPattern::parse("assets").matches("[10:00:00] java: 3/120"));
        assert!(LogPattern::parse("S.und").matches("Sound engine started"));
        assert!(LogPattern::parse(r"^\[game\]").matches("[game] Sound engine started"));
        assert!(!LogPattern::parse(r"^\[game\]").matches("[game:err] LWJGL warning"));
        assert!(LogPattern::parse("started$").matches("[game] Sound engine started"));
        assert!(!LogPattern::parse("started$").matches("[game] started engine"));
        assert!(LogPattern::parse("a.*z").matches("abcz"));
        assert!(LogPattern::parse("ab*c").matches("ac"));
        assert!(LogPattern::parse("ab*c").matches("abbbc"));
        assert!(LogPattern::parse("*").matches("* literal star"), "a leading star is a literal");
        assert!(!LogPattern::parse("*").matches("no star"));
        // Unsupported syntax (here a group) matches literally, never panics.
        assert!(!LogPattern::parse("warn(ing)?").matches("warning"));
        // The backtracking budget keeps a pathological pattern bounded on a long line.
        let long = "x".repeat(4096);
        assert!(!LogPattern::parse(".*y").matches(&long));
    }

    #[test]
    fn log_search_persists_clears_and_copy_queues_filtered_text() {
        let (_root, paths, mut app) = fresh_app("log-persist");
        app.push_log(LogKind::Launcher, "alpha line".into());
        app.push_log(LogKind::GameOut, "[game] beta line".into());

        app.perform(Action::FocusField(Field::LogSearch));
        for ch in "alpha".chars() {
            assert!(app.on_char(ch as u32));
        }
        assert!(app.on_key_down(0x0D), "Enter commits the search field");
        assert_eq!(
            GuiConfig::load(&paths.own, &paths.lunar_settings).log_search,
            "alpha"
        );

        app.perform(Action::ToggleLogRegex);
        assert!(GuiConfig::load(&paths.own, &paths.lunar_settings).log_regex);

        app.perform(Action::CopyLogs);
        match app.take_external().as_slice() {
            [External::CopyText(text)] => {
                assert!(text.contains("alpha line"));
                assert!(!text.contains("beta line"), "copy follows the filter");
            }
            other => panic!("expected CopyText, got {other:?}"),
        }

        app.perform(Action::ClearLogSearch);
        assert_eq!(app.config.log_search, "");
        assert_eq!(
            GuiConfig::load(&paths.own, &paths.lunar_settings).log_search,
            ""
        );

        // An empty filter result refuses to copy.
        app.config.log_search = "no-such-line".into();
        app.perform(Action::CopyLogs);
        assert!(app.take_external().is_empty());
    }

    #[test]
    fn relaunch_action_starts_a_launch_and_refuses_while_busy() {
        let (_root, _paths, mut app) = fresh_app("relaunch");
        app.perform(Action::RelaunchLaunch);
        assert!(app.launch_is_busy());
        assert!(matches!(
            app.take_external().as_slice(),
            [External::StartLaunch(_)]
        ));
        app.perform(Action::RelaunchLaunch);
        assert!(app.take_external().is_empty(), "no second launch while busy");
        assert_eq!(app.status_tone, Tone::Warn);
        app.handle_worker_event(WorkerEvent::Cancelled { stage: Stage::Account });
        app.perform(Action::RelaunchLaunch);
        assert!(matches!(
            app.take_external().as_slice(),
            [External::StartLaunch(_)]
        ));
    }

    #[test]
    fn paint_smoke_all_screens_and_states() {
        let (_root, _paths, mut app) = fresh_app("paint");
        // Renderer construction needs a GDI DC; skip silently only if the test host has none.
        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        app.paint(&mut r, 1120, 720); // Home, Idle

        app.perform(Action::Play);
        let _ = app.take_external();
        app.paint(&mut r, 1120, 720); // Preparing, pulsing bar
        app.handle_worker_event(WorkerEvent::Log(
            "[10:00:00] assets: index 1.8 (400 objects) at C:\\mc\\assets".into(),
        ));
        app.on_pulse_tick();
        app.paint(&mut r, 1120, 720); // Preparing, determinate bar
        app.handle_worker_event(WorkerEvent::Progress { done: 100, total: 400 });
        app.paint(&mut r, 1120, 720);
        app.handle_worker_event(WorkerEvent::Stage(Stage::Spawn));
        app.paint(&mut r, 1120, 720); // Launching
        app.handle_worker_event(WorkerEvent::Spawned { pid: 1, java: "java.exe".into() });
        let _ = app.take_external();
        app.handle_worker_event(WorkerEvent::GameLine { stream: Stream::Stderr, line: "err line".into() });
        app.paint(&mut r, 1120, 720); // Running
        app.perform(Action::CancelLaunch);
        app.paint(&mut r, 1120, 720); // Exiting
        app.handle_worker_event(WorkerEvent::Exited { code: Some(1), secs: 1.2 });
        app.paint(&mut r, 1120, 720); // Exited

        app.perform(Action::Play);
        let _ = app.take_external();
        app.handle_worker_event(WorkerEvent::Log(
            "[10:00:01] error: Libraries: missing: version manifest not found".into(),
        ));
        app.handle_worker_event(WorkerEvent::Failed {
            stage: Stage::Libraries,
            message: "missing: version manifest not found".into(),
        });
        app.paint(&mut r, 1120, 720); // Failed with card

        // Smallest supported client (940x620 DIP) still paints the failure card path.
        if let Ok(mut small) = Renderer::new(940, 620, 96) {
            app.paint(&mut small, 940, 620);
        }

        for filter in [LogFilter::Game, LogFilter::Launcher, LogFilter::All] {
            app.perform(Action::LogFilter(filter));
            app.screen = Screen::Logs;
            app.paint(&mut r, 1120, 720);
        }
        for screen in [Screen::Settings, Screen::Profiles, Screen::Servers, Screen::Home] {
            app.screen = screen;
            app.paint(&mut r, 1120, 720);
        }
        // Version dropdown open on Home.
        app.screen = Screen::Home;
        app.perform(Action::VersionChip);
        app.paint(&mut r, 1120, 720);
        app.perform(Action::DismissVersionMenu);
        // Accounts drawer open on Home.
        app.perform(Action::AccountChip);
        app.paint(&mut r, 1120, 720);
        app.perform(Action::DrawerDismiss);
        // Empty Logs tab paints its hint.
        let (_root2, _paths2, mut empty) = fresh_app("paint-empty");
        empty.screen = Screen::Logs;
        empty.paint(&mut r, 1120, 720);
    }

    #[test]
    fn real_worker_failed_path_drains_through_app() {
        use windows::Win32::Foundation::HWND;

        let (root, paths, mut app) = fresh_app("realworker");
        let mc_root = root.0.join("mc-empty");
        std::fs::create_dir_all(&mc_root).unwrap();
        let mut cfg = app.config.clone();
        cfg.account.mode = "offline".to_string();
        cfg.account.offline_name = "Dev".to_string();
        let job = LaunchJob {
            config: cfg,
            paths: paths.clone(),
            mc_root,
            accounts_path: paths.lunar_dir.join("settings").join("game").join("accounts.json"),
            exe_dir: None,
            refresh_tokens: false,
            lunar_memory_mb: None,
            extra_game_args: Vec::new(),
        };
        // Null HWND: the wake PostMessage fails harmlessly; the test polls the worker instead.
        app.attach_worker(worker::start_launch(HWND::default(), job));
        let deadline = Instant::now() + Duration::from_secs(10);
        while !app.worker.as_ref().map_or(true, |w| w.is_finished()) {
            assert!(Instant::now() < deadline, "worker did not finish in time");
            thread::sleep(Duration::from_millis(10));
        }
        app.drain_worker();
        assert!(matches!(
            app.launch,
            LaunchState::Failed { stage: Stage::Libraries, .. }
        ));
        assert!(app.worker.is_none(), "terminal event reclaims the worker handle");
        assert!(app.status_tone == Tone::Error);
        assert!(app.logs.iter().any(|e| e.text.contains("account: offline:Dev (offline)")));
        assert!(app.logs.iter().any(|e| e.text.contains("version manifest not found")));
        assert!(!paths.lunar_dir.exists(), "no writes under .lunarclient");
        assert!(paths.logs_dir.is_dir(), "launcher log directory created");
    }

    // -----------------------------------------------------------------------
    // Day 4: accounts drawer, profiles, servers, version picker
    // -----------------------------------------------------------------------

    const LOCAL_A: &str = "aaaa0000000000000000000000000001";
    const LOCAL_B: &str = "bbbb0000000000000000000000000002";
    const UUID_A: &str = "a125a7904a344c52be4ef104e3ea6d6e";
    const UUID_B: &str = "b125a7904a344c52be4ef104e3ea6d6f";
    const SECRET_TOKEN: &str = "opaque-access-token-DO-NOT-SHOW";

    fn lunar_accounts_path(paths: &ConfigPaths) -> PathBuf {
        ojbs_accounts::lunar::accounts_path(&paths.lunar_dir)
    }

    fn write_accounts_fixture(paths: &ConfigPaths, active: Option<&str>, alpha_expiry: &str, beta_expiry: &str) {
        let path = lunar_accounts_path(paths);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut root = serde_json::json!({
            "accounts": {
                LOCAL_A: {
                    "accessToken": SECRET_TOKEN,
                    "accessTokenExpiresAt": alpha_expiry,
                    "localId": LOCAL_A,
                    "refreshToken": "rt-alpha-SECRET",
                    "minecraftProfile": { "id": UUID_A, "name": "Alpha" },
                    "type": "Xbox",
                    "username": "Alpha"
                },
                LOCAL_B: {
                    "accessToken": SECRET_TOKEN,
                    "accessTokenExpiresAt": beta_expiry,
                    "localId": LOCAL_B,
                    "refreshToken": "rt-beta-SECRET",
                    "minecraftProfile": { "id": UUID_B, "name": "Beta" },
                    "type": "Xbox",
                    "username": "Beta"
                }
            }
        });
        if let Some(id) = active {
            root["activeAccountLocalId"] = serde_json::Value::String(id.to_string());
        }
        std::fs::write(&path, serde_json::to_vec_pretty(&root).unwrap()).unwrap();
    }

    fn index_of(app: &App, name: &str) -> usize {
        app.accounts
            .iter()
            .position(|r| {
                r.name.eq_ignore_ascii_case(name)
                    || r.display_name().eq_ignore_ascii_case(name)
            })
            .expect("account row present")
    }

    /// One merged row as the drawer would build it, for tests that do not need a store.
    fn fake_summary(index: usize) -> AccountSummary {
        AccountSummary {
            key: format!("{index:032x}"),
            store_id: Some(format!("store-{index:02}")),
            lunar_local_id: None,
            name: format!("Account {index:02}"),
            uuid: format!("{index:032x}"),
            label: format!("user{index}"),
            in_store: true,
            in_lunar: false,
            active: index == 0,
            lunar_active: false,
            expires_at: None,
            expired: false,
            needs_refresh: false,
            refreshable: true,
            metadata: None,
        }
    }

    #[test]
    fn accounts_drawer_lists_rows_switches_active_and_warns_about_running_lunar() {
        let root = TempRoot::new("drawer-switch");
        let paths = test_paths(&root.0);
        let far_future = "2099-01-01T00:00:00.000Z";
        let expired = "2000-01-01T00:00:00.000Z";
        write_accounts_fixture(&paths, Some(LOCAL_A), far_future, expired);
        std::fs::write(
            paths.lunar_dir.join("running-instances.json"),
            br#"[{"pid": 4321}]"#,
        )
        .unwrap();
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        // Startup load: one merged row per Lunar identity, expiry mapped, no token material.
        assert_eq!(app.accounts.len(), 2);
        assert_eq!(app.accounts[0].key, UUID_A);
        assert_eq!(app.active_account_label(), "Alpha");
        assert!(app.accounts[0].lunar_active);
        assert_eq!(app.accounts[1].key, UUID_B);
        assert_eq!(app.accounts[1].expires_at, Some(946_684_800));
        assert!(app.accounts[1].expired);
        let dump = format!("{:?}{:?}", app.accounts, app.accounts_notice);
        assert!(!dump.contains("SECRET"), "drawer rows never hold tokens: {dump}");

        // Chip toggles the overlay drawer; Escape closes it.
        app.perform(Action::AccountChip);
        assert!(app.drawer_open);
        assert!(app.on_key_down(0x1B));
        assert!(!app.drawer_open);

        // Switch on another account mirrors it into both stores and saves our mode.
        app.perform(Action::AccountChip);
        let account_file = lunar_accounts_path(&paths);
        let original = std::fs::read(&account_file).unwrap();
        let idx_b = index_of(&app, "Beta");
        app.perform(Action::SwitchAccount(idx_b));
        assert_eq!(app.config.account.mode, "lunar");
        assert_eq!(
            GuiConfig::load(&paths.own, &paths.lunar_settings).account.mode,
            "lunar"
        );
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&account_file).unwrap()).unwrap();
        assert_eq!(saved["activeAccountLocalId"], LOCAL_B);
        assert_eq!(
            std::fs::read(paths.lunar_dir.join("settings").join("game").join("accounts.json.ojbs.bak")).unwrap(),
            original,
            "Lunar store keeps its backup"
        );
        // The ojbs store was written by the manager's atomic save too.
        let store_path = paths.data_dir.join("accounts.json");
        assert!(store_path.is_file());
        let store_text = std::fs::read_to_string(&store_path).unwrap();
        assert!(store_text.contains("Beta"), "{store_text}");
        assert_eq!(app.active_account_label(), "Beta");
        let (tone, notice) = app.accounts_notice.clone().unwrap();
        assert_eq!(tone, Tone::Ok);
        assert!(notice.contains("Active account set to Beta"), "{notice}");
        let restart = app.accounts_restart_note.clone().unwrap();
        assert!(restart.contains("4321") && restart.contains("Restart Lunar"), "{restart}");
        assert!(!format!("{notice}{restart}").contains("SECRET"));
        // Rows reloaded: Beta is now the active ojbs row.
        assert_eq!(app.accounts[0].name, "Beta");
        assert!(app.accounts[0].active);

        // Offline mode then Switch on the active account keeps both stores consistent.
        app.perform(Action::FocusField(Field::OfflineName));
        app.offline_input = "Steve".to_string();
        app.perform(Action::UseOffline);
        assert_eq!(app.config.account.mode, "offline");
        assert_eq!(app.active_account_label(), "Steve");
        let idx_active = index_of(&app, "Beta");
        app.perform(Action::SwitchAccount(idx_active));
        assert_eq!(app.config.account.mode, "lunar");
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&account_file).unwrap()).unwrap();
        assert_eq!(saved["activeAccountLocalId"], LOCAL_B);
        let (_, notice) = app.accounts_notice.clone().unwrap();
        assert!(notice.contains("Active account set to Beta"), "{notice}");

        // Closing the drawer clears the restart warning and unfocuses the offline field.
        app.perform(Action::FocusField(Field::OfflineName));
        app.perform(Action::CloseDrawer);
        assert!(!app.drawer_open);
        assert!(app.accounts_restart_note.is_none());
        assert_eq!(app.focus, None);
    }

    #[test]
    fn accounts_drawer_offline_field_typing_validation_and_persistence() {
        let root = TempRoot::new("drawer-offline");
        let paths = test_paths(&root.0);
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        assert!(!paths.lunar_dir.exists(), "no Lunar dir created by startup");
        app.perform(Action::AccountChip);
        assert!(app.accounts_error.is_none(), "a missing store is just empty");
        assert!(app.accounts.is_empty());

        app.perform(Action::FocusField(Field::OfflineName));
        assert_eq!(app.cursor_style(), CursorStyle::Arrow, "no hover yet");
        // Clear "Player" with backspaces, then type a new name; control chars ignored.
        for _ in 0..6 {
            assert!(app.on_key_down(0x08));
        }
        assert_eq!(app.offline_input, "");
        assert!(!app.on_char(0x0D), "control characters are rejected");
        for ch in "Notch".chars() {
            assert!(app.on_char(ch as u32));
        }
        assert_eq!(app.offline_input, "Notch");
        // Field caps at 16 characters.
        app.offline_input.clear();
        for _ in 0..20 {
            app.on_char('a' as u32);
        }
        assert_eq!(app.offline_input.len(), 16);

        // Invalid names never switch the mode and never write Lunar files.
        app.offline_input = "   ".to_string();
        app.perform(Action::UseOffline);
        assert_eq!(app.config.account.mode, "lunar");
        let (tone, notice) = app.accounts_notice.clone().unwrap();
        assert_eq!(tone, Tone::Error);
        assert!(notice.contains("1-16 characters"), "{notice}");

        // Valid name switches to offline, persists in launcher.json only.
        app.perform(Action::FocusField(Field::OfflineName));
        app.offline_input.clear();
        for ch in "Steve".chars() {
            app.on_char(ch as u32);
        }
        app.perform(Action::UseOffline);
        assert_eq!(app.config.account.mode, "offline");
        assert_eq!(app.config.account.offline_name, "Steve");
        assert_eq!(app.active_account_label(), "Steve");
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.account.mode, "offline");
        assert_eq!(saved.account.offline_name, "Steve");
        assert!(!paths.lunar_dir.exists(), "offline mode never creates .lunarclient");
        assert_eq!(app.accounts_notice.as_ref().unwrap().0, Tone::Ok);
        let dump = format!("{:?}", app.accounts_notice);
        assert!(!dump.contains("SECRET"));
    }

    #[test]
    fn refresh_action_queues_worker_refuses_parallel_and_applies_events() {
        let root = TempRoot::new("drawer-refresh");
        let paths = test_paths(&root.0);
        let far_future = "2099-01-01T00:00:00.000Z";
        let soon = ojbs_accounts::jwt::format_iso8601(worker::unix_secs_now() + 120);
        write_accounts_fixture(&paths, Some(LOCAL_A), &soon, far_future);
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        app.perform(Action::AccountChip);

        let idx_a = index_of(&app, "Alpha");
        app.perform(Action::RefreshAccount(idx_a));
        assert_eq!(app.refreshing.as_deref(), Some(LOCAL_A));
        let ops = app.take_external();
        match ops.as_slice() {
            [External::StartRefresh { accounts_path, local_id }] => {
                assert_eq!(accounts_path, &lunar_accounts_path(&paths));
                assert_eq!(local_id, LOCAL_A);
            }
            other => panic!("expected StartRefresh, got {other:?}"),
        }
        assert_eq!(app.accounts_notice.as_ref().unwrap().0, Tone::Info);

        // A second click while refreshing is refused without queueing another worker.
        let idx_b = index_of(&app, "Beta");
        app.perform(Action::RefreshAccount(idx_b));
        assert_eq!(app.accounts_notice.as_ref().unwrap().0, Tone::Warn);
        assert!(app.take_external().is_empty());
        assert_eq!(app.refreshing.as_deref(), Some(LOCAL_A));

        // Progress line lands in drawer lines + launcher log.
        app.handle_refresh_event(RefreshEvent::Progress(
            "accounts: refreshing token for Alpha…".to_string(),
        ));
        assert_eq!(app.refresh_lines.len(), 1);
        assert!(app.logs.iter().any(|e| e.text.contains("accounts: refreshing token for Alpha")));

        // Simulate the offline refresh store update, then deliver Done.
        let account_path = lunar_accounts_path(&paths);
        let outcome = accounts::refresh_account_at(&account_path, LOCAL_A, true, worker::unix_secs_now(), &mut |rt| {
            assert_eq!(rt, "rt-alpha-SECRET");
            Ok(ojbs_accounts::auth::MinecraftProfile {
                name: "Alpha".to_string(),
                uuid: UUID_A.to_string(),
                access_token: "e30.eyJleHAiOjQxMDI0NDQ4MDB9.sig".to_string(),
                refresh_token: "rotated-refresh".to_string(),
            })
        })
        .unwrap();
        assert!(matches!(outcome, accounts::RefreshOutcome::Refreshed { .. }));
        app.handle_refresh_event(RefreshEvent::Done {
            local_id: LOCAL_A.to_string(),
            ok: true,
            message: "Refreshed token for Alpha; new expiry 2099-12-31 23:59 UTC.".to_string(),
        });
        assert_eq!(app.refreshing, None);
        assert!(app.refresh.is_none());
        let (tone, notice) = app.accounts_notice.clone().unwrap();
        assert_eq!(tone, Tone::Ok);
        assert!(notice.contains("Refreshed token for Alpha"), "{notice}");
        assert_eq!(app.status_title, "Accounts");
        assert_eq!(app.status_tone, Tone::Ok);
        let alpha = app.accounts.iter().find(|r| r.name == "Alpha").unwrap();
        assert_eq!(alpha.expires_at, Some(4_102_444_800));
        assert!(accounts::expiry_text(alpha.expires_at, worker::unix_secs_now()).0.contains("valid until"));
        // Done mirrors the refreshed Lunar entry into our store through the manager.
        let store = ojbs_accounts::store::AccountStore::load(&paths.data_dir.join("accounts.json")).unwrap();
        assert!(store.find("Alpha").is_ok());

        // Accounts without a refresh token are refused before any worker starts.
        let root2 = TempRoot::new("drawer-refresh-no-token");
        let paths2 = test_paths(&root2.0);
        let doc = serde_json::json!({
            "activeAccountLocalId": LOCAL_A,
            "accounts": {
                LOCAL_A: {
                    "accessToken": "opaque",
                    "accessTokenExpiresAt": far_future,
                    "localId": LOCAL_A,
                    "refreshToken": "",
                    "minecraftProfile": { "id": UUID_A, "name": "Alpha" },
                    "type": "Xbox"
                }
            }
        });
        let path2 = lunar_accounts_path(&paths2);
        std::fs::create_dir_all(path2.parent().unwrap()).unwrap();
        std::fs::write(&path2, serde_json::to_vec(&doc).unwrap()).unwrap();
        let cfg2 = GuiConfig::load(&paths2.own, &paths2.lunar_settings);
        let mut app2 = App::new(cfg2, paths2);
        assert!(!app2.accounts[0].refreshable);
        app2.perform(Action::RefreshAccount(0));
        assert_eq!(app2.refreshing, None);
        assert!(app2.take_external().is_empty());
        assert_eq!(app2.accounts_notice.as_ref().unwrap().0, Tone::Error);
        assert!(app2.accounts_notice.as_ref().unwrap().1.contains("no refresh token"));
    }

    #[test]
    fn add_microsoft_account_queues_sign_in_and_events_fill_rows() {
        let root = TempRoot::new("drawer-signin");
        let paths = test_paths(&root.0);
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        app.perform(Action::AddMicrosoftAccount);
        match app.take_external().as_slice() {
            [External::StartSignIn {
                accounts_path,
                lunar_dir,
            }] => {
                assert_eq!(accounts_path, &lunar_accounts_path(&paths));
                assert_eq!(lunar_dir, &paths.lunar_dir);
            }
            other => panic!("expected StartSignIn, got {other:?}"),
        }
        assert!(app
            .sign_in_rows
            .iter()
            .any(|line| line.contains("Opening Microsoft sign-in")));

        app.handle_sign_in_event(SignInEvent::Code {
            user_code: "ABCD-EFGH".to_string(),
            verification_uri: "https://microsoft.com/link".to_string(),
            expires_at: 1_800_000_900,
            interval_secs: 5,
        });
        assert!(app.sign_in_rows.iter().any(|line| line.contains("ABCD-EFGH")));
        assert!(app.sign_in_rows.iter().any(|line| line.contains("expires")));
        assert_eq!(app.accounts_notice.as_ref().unwrap().0, Tone::Info);

        // Repeated poll ticks collapse into one waiting row.
        app.handle_sign_in_event(SignInEvent::Progress("waiting…".to_string()));
        app.handle_sign_in_event(SignInEvent::Progress("waiting…".to_string()));
        assert_eq!(
            app.sign_in_rows
                .iter()
                .filter(|line| line.as_str() == "waiting…")
                .count(),
            1
        );

        // Cancel without an attached worker queues nothing.
        app.perform(Action::CancelSignIn);
        assert!(app.take_external().is_empty());

        app.handle_sign_in_event(SignInEvent::Done {
            ok: false,
            message: "Sign-in cancelled.".to_string(),
            local_id: None,
        });
        assert!(app.sign_in.is_none());
        assert_eq!(app.accounts_notice.as_ref().unwrap().0, Tone::Error);
        assert_eq!(app.status_title, "Accounts");
    }

    #[test]
    fn account_rows_merge_stores_with_metadata_sections_and_refresh_deadline() {
        let root = TempRoot::new("manager-rows");
        let paths = test_paths(&root.0);
        let soon = ojbs_accounts::jwt::format_iso8601(worker::unix_secs_now() + 60);
        write_accounts_fixture(
            &paths,
            Some(LOCAL_A),
            &soon,
            "2099-01-01T00:00:00.000Z",
        );
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        // One ojbs-only identity with rank + skin metadata, written through the manager.
        const UUID_C: &str = "c125a7904a344c52be4ef104e3ea6d70";
        let mut manager = AccountManager::open(app.account_manager_paths()).unwrap();
        manager.add_profile(
            &ojbs_accounts::auth::MinecraftProfile {
                name: "Solo".to_string(),
                uuid: UUID_C.to_string(),
                access_token: "opaque-solo".to_string(),
                refresh_token: "rt-solo".to_string(),
            },
            "main",
        );
        manager
            .set_metadata(
                "Solo",
                AccountMetadata::default()
                    .with_rank(Rank {
                        id: "MVP".into(),
                        name: "MVP+".into(),
                        color_hex: "#FFAA00".into(),
                    })
                    .with_skin("https://textures.minecraft.net/texture/abc", SkinVariant::Slim),
            )
            .unwrap();
        manager.save().unwrap();
        drop(manager);

        app.reload_accounts();
        assert_eq!(app.accounts.len(), 3, "one row per identity, no duplicates");
        let solo = app.accounts.iter().find(|a| a.name == "Solo").unwrap();
        assert!(solo.in_store && !solo.in_lunar);
        assert_eq!(solo.metadata.as_ref().unwrap().rank_display_name(), "MVP+");
        assert_eq!(
            solo.metadata.as_ref().unwrap().skin.as_ref().unwrap().variant,
            SkinVariant::Slim
        );
        assert!(account_meta_line(solo).contains("rank MVP+"));
        assert!(account_meta_line(solo).contains("slim skin"));

        // Ojbs rows first, then the Lunar-only identities.
        let sections = account_sections(&app.accounts);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].0, AccountSection::Ojbs);
        assert_eq!(sections[0].1.len(), 1);
        assert_eq!(sections[1].0, AccountSection::Lunar);
        assert_eq!(sections[1].1.len(), 2);
        assert_eq!(
            account_drawer_items(&app.accounts)
                .iter()
                .filter(|item| matches!(item, AccountDrawerItem::Section(..)))
                .count(),
            2
        );

        // The near expiry is the next refresh deadline.
        let deadline = app.accounts_deadline.clone().expect("refreshable expiry scheduled");
        assert!(deadline.at <= worker::unix_secs_now() + 120);
        assert!(app.refresh_deadline_text(worker::unix_secs_now()).contains("UTC"));

        // Rows and the deadline stay token-free.
        let dump = format!("{:?}{:?}", app.accounts, app.accounts_deadline);
        assert!(
            !dump.contains("opaque-solo")
                && !dump.contains("rt-solo")
                && !dump.contains("SECRET"),
            "{dump}"
        );
    }

    #[test]
    fn accounts_drawer_registers_switch_remove_refresh_and_bulk_actions() {
        let root = TempRoot::new("drawer-hits");
        let paths = test_paths(&root.0);
        write_accounts_fixture(
            &paths,
            Some(LOCAL_A),
            "2099-01-01T00:00:00.000Z",
            "2099-01-01T00:00:00.000Z",
        );
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        app.perform(Action::AccountChip);
        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        app.paint(&mut r, 1120, 720);

        fn has(app: &App, f: impl Fn(&Action) -> bool) -> bool {
            app.hits.iter().any(|hit| f(&hit.action))
        }
        // Row 0 is the active account: no Switch hit, the rest still offer their actions.
        assert!(!has(&app, |a| matches!(a, Action::SwitchAccount(0))));
        assert!(has(&app, |a| matches!(a, Action::SwitchAccount(1))));
        assert!(has(&app, |a| matches!(a, Action::RefreshAccount(1))));
        assert!(has(&app, |a| matches!(a, Action::RemoveAccount(1))));
        for expected in [
            Action::RefreshDueAccounts,
            Action::ImportLunarAccounts,
            Action::AddFromAltManager,
            Action::ExportAccountsJson,
            Action::ImportAccountsJson,
            Action::ReloadAccounts,
            Action::AddMicrosoftAccount,
        ] {
            assert!(
                app.hits.iter().any(|hit| hit.action == expected),
                "missing {expected:?}"
            );
        }
    }

    #[test]
    fn switch_remove_and_imports_dispatch_through_the_manager_and_save() {
        let root = TempRoot::new("manager-dispatch");
        let paths = test_paths(&root.0);
        write_accounts_fixture(
            &paths,
            Some(LOCAL_A),
            "2099-01-01T00:00:00.000Z",
            "2099-01-01T00:00:00.000Z",
        );
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        let store_path = paths.data_dir.join("accounts.json");

        // Switch persists both stores through AccountManager::save.
        let idx = index_of(&app, "Beta");
        app.perform(Action::SwitchAccount(idx));
        assert!(store_path.is_file(), "the ojbs store was written");
        let store = ojbs_accounts::store::AccountStore::load(&store_path).unwrap();
        assert_eq!(store.active().unwrap().name, "Beta");
        let lunar = ojbs_accounts::lunar::LunarStore::load(&lunar_accounts_path(&paths)).unwrap();
        assert_eq!(lunar.active_local_id().as_deref(), Some(LOCAL_B));

        // Remove drops the identity from both stores and saves.
        let idx = index_of(&app, "Alpha");
        app.perform(Action::RemoveAccount(idx));
        assert!(app.accounts.iter().all(|a| a.name != "Alpha"));
        let lunar = ojbs_accounts::lunar::LunarStore::load(&lunar_accounts_path(&paths)).unwrap();
        assert!(lunar.accounts().iter().all(|a| a.display_name() != "Alpha"));
        assert_eq!(app.accounts_notice.as_ref().unwrap().0, Tone::Info);

        // Alt manager import reads <mc root>/lunar/altmanager.json and saves.
        app.mc_root = root.0.join("mc");
        let alt_path = lunar_alt_store::altmanager_path(&app.mc_root);
        std::fs::create_dir_all(alt_path.parent().unwrap()).unwrap();
        std::fs::write(
            &alt_path,
            serde_json::to_vec(&serde_json::json!([
                {
                    "username": "AltOne",
                    "uuid": "d125a7904a344c52be4ef104e3ea6d71",
                    "accessToken": "alt-token",
                    "refreshToken": "alt-refresh",
                    "cracked": false,
                    "lastUsed": 1
                }
            ]))
            .unwrap(),
        )
        .unwrap();
        app.perform(Action::AddFromAltManager);
        assert!(app.accounts.iter().any(|a| a.name == "AltOne"));
        let store = ojbs_accounts::store::AccountStore::load(&store_path).unwrap();
        assert!(store.find("AltOne").is_ok());
        let notice = app.accounts_notice.clone().unwrap();
        assert_eq!(notice.0, Tone::Ok);
        assert!(notice.1.contains("Alt manager import"), "{notice:?}");

        // Import Lunar store: Alpha is back in Lunar's file, so the action merges it again.
        write_accounts_fixture(
            &paths,
            Some(LOCAL_A),
            "2099-01-01T00:00:00.000Z",
            "2099-01-01T00:00:00.000Z",
        );
        assert!(!app.accounts.iter().any(|a| a.name == "Alpha"));
        app.perform(Action::ImportLunarAccounts);
        assert!(app.accounts.iter().any(|a| a.name == "Alpha"));
        let store = ojbs_accounts::store::AccountStore::load(&store_path).unwrap();
        assert!(store.find("Alpha").is_ok());
        assert_eq!(app.accounts_notice.as_ref().unwrap().0, Tone::Ok);
        assert!(!format!("{:?}", app.accounts_notice).contains("SECRET"));
    }

    #[test]
    fn export_and_import_json_round_trip_through_the_drawer() {
        let root = TempRoot::new("export-roundtrip");
        let paths = test_paths(&root.0);
        write_accounts_fixture(
            &paths,
            Some(LOCAL_A),
            "2099-01-01T00:00:00.000Z",
            "2099-01-01T00:00:00.000Z",
        );
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        // Metadata rides along in the export and comes back on import.
        let mut manager = AccountManager::open(app.account_manager_paths()).unwrap();
        manager
            .set_metadata("Alpha", AccountMetadata::default().with_display_name("Main"))
            .unwrap();
        manager.save().unwrap();
        drop(manager);
        app.reload_accounts();
        let rows_before = app.accounts.len();

        app.perform(Action::ExportAccountsJson);
        let export_path = app.accounts_export_path();
        assert!(export_path.is_file());
        let text = std::fs::read_to_string(&export_path).unwrap();
        assert!(text.contains(SECRET_TOKEN), "the export is a credential");
        assert_eq!(app.accounts_notice.as_ref().unwrap().0, Tone::Ok);

        // A fresh app over an empty root imports the same file.
        let root_b = TempRoot::new("export-roundtrip-target");
        let paths_b = test_paths(&root_b.0);
        let cfg_b = GuiConfig::load(&paths_b.own, &paths_b.lunar_settings);
        let mut target = App::new(cfg_b, paths_b.clone());
        std::fs::create_dir_all(&paths_b.data_dir).unwrap();
        std::fs::copy(&export_path, target.accounts_export_path()).unwrap();
        target.perform(Action::ImportAccountsJson);
        assert_eq!(target.accounts.len(), rows_before);
        let imported = target.accounts.iter().find(|a| a.name == "Alpha").unwrap();
        assert_eq!(imported.metadata.as_ref().unwrap().display_name, "Main");
        assert!(
            paths_b.data_dir.join("accounts.json").is_file(),
            "the import was persisted by the manager"
        );
        assert_eq!(target.accounts_notice.as_ref().unwrap().0, Tone::Ok);
    }

    #[test]
    fn refresh_due_action_queues_the_soonest_lunar_backed_account() {
        let root = TempRoot::new("refresh-due");
        let paths = test_paths(&root.0);
        let soon = ojbs_accounts::jwt::format_iso8601(worker::unix_secs_now() + 60);
        write_accounts_fixture(&paths, Some(LOCAL_A), &soon, "2099-01-01T00:00:00.000Z");
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        app.perform(Action::RefreshDueAccounts);
        assert_eq!(app.refreshing.as_deref(), Some(LOCAL_A));
        match app.take_external().as_slice() {
            [External::StartRefresh { local_id, .. }] => assert_eq!(local_id, LOCAL_A),
            other => panic!("expected StartRefresh, got {other:?}"),
        }

        // Done finishes the queue; nothing restarts.
        app.handle_refresh_event(RefreshEvent::Done {
            local_id: LOCAL_A.to_string(),
            ok: true,
            message: "refreshed".to_string(),
        });
        assert!(app.refresh_queue.is_empty());
        assert_eq!(app.refreshing, None);
    }

    #[test]
    fn profiles_tab_uses_profile_locally_and_opens_folder_without_writing_lunar() {
        let root = TempRoot::new("profiles");
        let paths = test_paths(&root.0);
        let game = profiles::game_settings_dir(&paths.lunar_dir);
        std::fs::create_dir_all(game.join("Default")).unwrap();
        std::fs::create_dir_all(game.join("Arena PvP").join("mods")).unwrap();
        let manager = game.join("profile_manager.json");
        std::fs::write(
            &manager,
            serde_json::to_vec(&serde_json::json!([
                {"name": "Default", "displayName": "Default", "default": true, "active": true, "iconName": "", "server": ""},
                {"name": "Arena PvP", "displayName": "Arena PvP", "default": false, "active": false, "iconName": "crossed-swords", "server": ""}
            ]))
            .unwrap(),
        )
        .unwrap();
        std::fs::write(game.join("Arena PvP").join("general.json"), br#"{"nametag":true,"chatHeight":true}"#).unwrap();
        std::fs::write(
            game.join("Arena PvP").join("mods.json"),
            br#"{"version":44,"coreVersion":4,"FPS":{"enabled":true},"CPS":{"enabled":true},"UHC":{"enabled":false}}"#,
        )
        .unwrap();
        std::fs::write(
            game.join("Arena PvP").join("mods").join("FPS.json"),
            br#"{"version":44,"coreVersion":4,"enabled":true}"#,
        )
        .unwrap();
        let manager_before = std::fs::read(&manager).unwrap();

        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        assert_eq!(app.profiles.len(), 2);
        assert_eq!(app.selected_profile, Some(0));
        assert!(app.profiles_error.is_none());

        app.perform(Action::Nav(Screen::Profiles));
        app.perform(Action::SelectProfile(1));
        assert_eq!(app.selected_profile, Some(1));
        let summary = app.profiles[1].clone();
        assert_eq!(summary.entry.display_name, "Arena PvP");
        assert_eq!(summary.entry.icon_name, "crossed-swords");
        assert_eq!(summary.general_keys, 2);
        assert_eq!((summary.mods_enabled, summary.mods_total, summary.mod_overrides), (2, 3, 1));

        // Use in launcher writes only our launcher.json profileName.
        app.perform(Action::UseProfile(1));
        assert_eq!(app.config.profile_name, "Arena PvP");
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.profile_name, "Arena PvP");
        assert_eq!(std::fs::read(&manager).unwrap(), manager_before, "Lunar file untouched");
        assert_eq!(app.status_tone, Tone::Ok);

        // Open folder queues ShellExecuteW path when the folder exists.
        app.perform(Action::OpenProfileFolder(1));
        assert_eq!(
            app.take_external(),
            vec![External::OpenPath(game.join("Arena PvP"))]
        );

        // Missing folder -> error, nothing queued.
        std::fs::remove_dir_all(game.join("Arena PvP")).unwrap();
        app.perform(Action::OpenProfileFolder(1));
        assert_eq!(app.status_tone, Tone::Error);
        assert!(app.take_external().is_empty());

        // Reload picks up a deleted profile_manager.json as an error state.
        std::fs::remove_file(&manager).unwrap();
        app.perform(Action::ReloadProfiles);
        assert!(app.profiles.is_empty());
        assert!(app.selected_profile.is_none());
        assert!(app.profiles_error.is_some());
        // Out-of-range actions are safe no-ops.
        app.perform(Action::UseProfile(9));
        assert_eq!(app.config.profile_name, "Arena PvP");
    }

    #[test]
    fn profile_write_actions_dispatch_through_the_store() {
        let root = TempRoot::new("profile-writes");
        let paths = test_paths(&root.0);
        let game = profiles::game_settings_dir(&paths.lunar_dir);
        std::fs::create_dir_all(game.join("Default")).unwrap();
        std::fs::create_dir_all(game.join("Arena PvP")).unwrap();
        let manager = game.join("profile_manager.json");
        std::fs::write(
            &manager,
            serde_json::to_vec(&serde_json::json!([
                {"name": "Default", "displayName": "Default", "default": true, "active": true},
                {"name": "Arena PvP", "displayName": "Arena PvP", "iconName": "crossed-swords"}
            ]))
            .unwrap(),
        )
        .unwrap();
        let mut app = App::new(GuiConfig::load(&paths.own, &paths.lunar_settings), paths.clone());
        assert!(app.profile_store.is_some());
        assert_eq!(app.profiles.len(), 2);

        app.perform(Action::CreateProfile);
        assert_eq!(app.profiles.len(), 3, "{}", app.status);
        assert_eq!(app.selected_profile, Some(2));
        assert_eq!(app.profiles_notice.as_ref().unwrap().0, Tone::Ok);

        app.perform(Action::DuplicateProfile(1));
        assert_eq!(app.profiles.len(), 4);
        assert!(app.profiles[2].entry.name.contains("Arena PvP"));

        // Rename starts inline editing; the second dispatch (or Enter) commits.
        app.perform(Action::RenameProfile(1));
        assert_eq!(app.renaming_profile, Some(1));
        assert_eq!(app.focus, Some(Field::ProfileName));
        app.profile_name_input = "Arena Renamed".to_string();
        app.perform(Action::RenameProfile(1));
        assert!(app.profiles.iter().any(|p| p.entry.name == "Arena Renamed"));
        assert_eq!(app.renaming_profile, None);

        // Icon + one setting edit go through set_meta / set_setting.
        let server = app.profiles[1].entry.server.clone();
        app.perform(Action::SetProfileIcon(1, "apple".into(), server));
        assert_eq!(app.profiles[1].entry.icon_name, "apple");
        app.perform(Action::EditProfileSetting(
            1,
            "general.json".into(),
            "nametag".into(),
            serde_json::json!(true),
        ));
        let general =
            std::fs::read_to_string(game.join("Arena Renamed").join("general.json")).unwrap();
        assert!(general.contains("\"nametag\": true"), "{general}");

        // Default is protected from rename and delete.
        app.perform(Action::DeleteProfile(0));
        assert_eq!(app.profiles.len(), 4);
        assert_eq!(app.profiles_notice.as_ref().unwrap().0, Tone::Error);
        app.perform(Action::RenameProfile(0));
        assert_eq!(app.renaming_profile, None);
        assert_eq!(app.profiles_notice.as_ref().unwrap().0, Tone::Error);

        // Delete moves the folder into .ojbs-backups.
        app.perform(Action::DeleteProfile(1));
        assert_eq!(app.profiles.len(), 3);
        let backups = game.join(profiles::BACKUP_DIR);
        assert!(backups.is_dir());
        assert!(std::fs::read_dir(&backups).unwrap().count() >= 1);

        // Unknown indices are no-ops, not panics.
        app.perform(Action::DuplicateProfile(99));
        app.perform(Action::DeleteProfile(99));
        app.perform(Action::SetProfileIcon(99, "x".into(), String::new()));
    }

    /// A second Lunar install under `root` with two profiles (one name conflicts with the
    /// destination fixture used by the import tests).
    fn lunar_import_source_fixture(root: &Path) -> PathBuf {
        let lunar = root.join("other-lunar");
        let game = profiles::game_settings_dir(&lunar);
        std::fs::create_dir_all(game.join("UHC")).unwrap();
        std::fs::create_dir_all(game.join("Local PvP")).unwrap();
        std::fs::write(game.join("UHC").join("general.json"), br#"{"nametag":true}"#).unwrap();
        std::fs::write(
            game.join("Local PvP").join("mods.json"),
            br#"{"FPS":{"enabled":true}}"#,
        )
        .unwrap();
        std::fs::write(
            game.join("profile_manager.json"),
            serde_json::to_vec(&serde_json::json!([
                {"name": "UHC", "displayName": "UHC"},
                {"name": "Local PvP", "displayName": "Local PvP"}
            ]))
            .unwrap(),
        )
        .unwrap();
        lunar
    }

    fn import_item(
        name: &str,
        action: LunarImportAction,
        target: &str,
    ) -> profiles::LunarImportItem {
        profiles::LunarImportItem {
            source_name: name.to_string(),
            display_name: name.to_string(),
            action,
            target_name: target.to_string(),
            note: String::new(),
            general_keys: 0,
            keybinds: 0,
            performance_keys: 0,
            mods_enabled: 0,
            mods_total: 0,
            mod_overrides: 0,
        }
    }

    #[test]
    fn lunar_import_outcome_text_counts_new_updated_skipped_and_failed() {
        let preview = LunarImportPreview {
            source: PathBuf::from(r"C:\other\.lunarclient\settings\game"),
            source_found: true,
            error: None,
            items: vec![
                import_item("A", LunarImportAction::Create, "A"),
                import_item("B", LunarImportAction::Update, "B"),
                import_item("C", LunarImportAction::Skip, ""),
            ],
        };
        let outcome = LunarImportOutcome {
            preview,
            imported: vec!["A".to_string(), "B".to_string()],
            failures: vec!["D: boom".to_string()],
        };
        assert_eq!(
            lunar_import_outcome_text(&outcome),
            "Lunar import: 1 new, 1 updated, 1 skipped, 1 failed."
        );
        // An import where everything was skipped still reads cleanly.
        let empty = LunarImportOutcome::default();
        assert_eq!(
            lunar_import_outcome_text(&empty),
            "Lunar import: 0 new, 0 updated, 0 skipped, 0 failed."
        );
    }

    #[test]
    fn lunar_import_preview_cancels_confirms_and_reimports_as_update() {
        let root = TempRoot::new("lunar-import");
        let paths = test_paths(&root.0);
        let game = profiles::game_settings_dir(&paths.lunar_dir);
        std::fs::create_dir_all(game.join("Default")).unwrap();
        std::fs::write(
            game.join("profile_manager.json"),
            serde_json::to_vec(&serde_json::json!([
                {"name": "Default", "displayName": "Default", "default": true, "active": true},
                {"name": "Local PvP", "displayName": "Local PvP"}
            ]))
            .unwrap(),
        )
        .unwrap();
        let source = lunar_import_source_fixture(&root.0);
        let source_game = profiles::game_settings_dir(&source);

        let mut app = App::new(
            GuiConfig::load(&paths.own, &paths.lunar_settings),
            paths.clone(),
        );
        app.perform(Action::Nav(Screen::Profiles));
        let before = app.profiles.len();
        app.lunar_import_source = source.display().to_string();

        // Open: pure preview, source and destination roots named.
        app.perform(Action::PreviewLunarImport);
        let preview = app.lunar_import_preview.clone().expect("panel opened");
        assert_eq!(preview.source, source_game);
        assert_eq!(preview.create_count(), 2);
        assert_eq!(preview.update_count(), 0);
        assert!(preview.importable() > 0);
        let uhc = preview.items.iter().find(|i| i.source_name == "UHC").unwrap();
        assert_eq!(uhc.target_name, "UHC");
        let conflict = preview.items.iter().find(|i| i.source_name == "Local PvP").unwrap();
        assert_eq!(conflict.target_name, "Local PvP 2", "conflict renamed");
        assert!(conflict.note.contains("renamed from"), "{}", conflict.note);
        assert_eq!(app.status_title, "Profiles");
        assert!(app.status.contains("2 profile(s) to import"), "{}", app.status);
        assert_eq!(app.profiles.len(), before, "preview writes nothing");

        // Cancel closes the panel and leaves the store alone.
        app.perform(Action::CancelLunarImport);
        assert!(app.lunar_import_preview.is_none());
        assert_eq!(app.profiles.len(), before);
        assert_eq!(app.status, "Lunar profile import cancelled.");

        // Confirm runs the import, reports counts and refreshes the list.
        app.perform(Action::PreviewLunarImport);
        app.perform(Action::ConfirmLunarImport);
        assert!(app.lunar_import_preview.is_none());
        assert_eq!(app.profiles.len(), before + 2);
        let outcome = app.lunar_import_outcome.clone().expect("outcome kept");
        assert_eq!(outcome.imported.len(), 2);
        assert!(outcome.failures.is_empty());
        assert_eq!(app.status_tone, Tone::Ok);
        assert_eq!(app.status, lunar_import_outcome_text(&outcome));
        assert_eq!(app.status, "Lunar import: 2 new, 0 updated, 0 skipped, 0 failed.");
        assert!(app.profiles.iter().any(|p| p.entry.name == "UHC"));
        assert!(app.profiles.iter().any(|p| p.entry.name == "Local PvP 2"));
        assert!(game.join("UHC").join(profiles::IMPORT_MARKER_FILE).is_file());
        assert!(game.join("UHC").join("general.json").is_file());

        // A second preview sees the markers: updates, never duplicates.
        app.perform(Action::PreviewLunarImport);
        let preview = app.lunar_import_preview.clone().unwrap();
        assert_eq!(preview.create_count(), 0);
        assert_eq!(preview.update_count(), 2);
        app.perform(Action::ConfirmLunarImport);
        assert_eq!(app.profiles.len(), before + 2, "no duplicate profiles");
        assert_eq!(app.status, "Lunar import: 0 new, 2 updated, 0 skipped, 0 failed.");
    }

    #[test]
    fn lunar_import_actions_map_and_paint_registers_the_panel() {
        let root = TempRoot::new("lunar-import-paint");
        let paths = test_paths(&root.0);
        let game = profiles::game_settings_dir(&paths.lunar_dir);
        std::fs::create_dir_all(game.join("Default")).unwrap();
        std::fs::write(
            game.join("profile_manager.json"),
            br#"[{"name":"Default","displayName":"Default","default":true,"active":true}]"#,
        )
        .unwrap();
        let source = lunar_import_source_fixture(&root.0);

        let mut app = App::new(
            GuiConfig::load(&paths.own, &paths.lunar_settings),
            paths.clone(),
        );
        app.screen = Screen::Profiles;
        app.lunar_import_source = source.display().to_string();
        app.perform(Action::PreviewLunarImport);
        assert!(app.lunar_import_preview.is_some());

        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        app.paint(&mut r, 1120, 720);
        fn has(app: &App, f: impl Fn(&Action) -> bool) -> bool {
            app.hits.iter().any(|hit| f(&hit.action))
        }
        assert!(has(&app, |a| matches!(a, Action::PreviewLunarImport)));
        assert!(has(&app, |a| matches!(a, Action::ConfirmLunarImport)));
        assert!(has(&app, |a| matches!(a, Action::CancelLunarImport)));
        assert!(has(&app, |a| matches!(a, Action::FocusField(Field::LunarImportSource))));

        // Escape closes the panel before it drops focus.
        app.perform(Action::FocusField(Field::LunarImportSource));
        assert!(app.on_key_down(0x1B));
        assert!(app.lunar_import_preview.is_none());
        assert_eq!(app.focus, None);
    }

    #[test]
    fn servers_tab_crud_persists_and_join_passes_quickplay_args() {
        let root = TempRoot::new("servers");
        let paths = test_paths(&root.0);
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        let path = servers::servers_path(&paths.data_dir);
        assert!(path.is_file(), "first run seeds servers.json");
        assert_eq!(app.servers.len(), 2);
        assert_eq!(app.selected_server, None);
        assert!(!paths.lunar_dir.exists());

        app.perform(Action::Nav(Screen::Servers));

        // Add a new entry through the form + keyboard path.
        app.perform(Action::NewServer);
        assert_eq!(app.server_form, ServerForm::default());
        app.perform(Action::FocusField(Field::ServerName));
        for ch in "Local Test".chars() {
            app.on_char(ch as u32);
        }
        assert!(app.on_key_down(0x09), "Tab moves to the next field");
        assert_eq!(app.focus, Some(Field::ServerAddress));
        for ch in "127.0.0.1".chars() {
            app.on_char(ch as u32);
        }
        app.perform(Action::FocusField(Field::ServerPort));
        for ch in "25567".chars() {
            app.on_char(ch as u32);
        }
        app.perform(Action::SaveServer);
        assert_eq!(app.servers.len(), 3);
        assert_eq!(app.selected_server, Some(2));
        assert_eq!(app.status_tone, Tone::Ok);
        assert_eq!(app.focus, None, "saving clears focus");
        let saved = servers::load_servers(&path);
        assert_eq!(saved.entries.len(), 3);
        assert_eq!(saved.entries[2].name, "Local Test");
        assert_eq!(saved.entries[2].port, Some(25567));

        // Invalid form is rejected without touching list or disk.
        let before = std::fs::read(&path).unwrap();
        app.perform(Action::NewServer);
        app.server_form.address = "bad address".to_string();
        app.perform(Action::SaveServer);
        assert_eq!(app.status_tone, Tone::Error);
        assert_eq!(app.servers.len(), 3);
        assert_eq!(std::fs::read(&path).unwrap(), before);

        // Select + edit the default Hypixel row (set explicit port 25566) and save.
        app.perform(Action::SelectServer(0));
        assert_eq!(app.server_form.name, "Hypixel");
        assert_eq!(app.server_form.address, "mc.hypixel.net");
        assert_eq!(app.server_form.port, "");
        app.perform(Action::FocusField(Field::ServerPort));
        for ch in "25566".chars() {
            app.on_char(ch as u32);
        }
        app.perform(Action::SaveServer);
        assert_eq!(app.servers[0].port, Some(25566));
        assert_eq!(servers::load_servers(&path).entries[0].port, Some(25566));

        // Join launches with quickplay args appended to the worker job.
        app.perform(Action::JoinServer(0));
        assert!(app.launch_is_busy());
        let ops = app.take_external();
        match ops.as_slice() {
            [External::StartLaunch(job)] => {
                assert_eq!(
                    job.extra_game_args,
                    vec!["--server", "mc.hypixel.net", "--port", "25566"]
                );
                assert_eq!(job.config.account.mode, "lunar");
            }
            other => panic!("expected StartLaunch, got {other:?}"),
        }
        // Join while a launch is active is ignored.
        app.perform(Action::JoinServer(1));
        assert!(app.take_external().is_empty());
        app.handle_worker_event(WorkerEvent::Cancelled { stage: Stage::Account });

        // Remove the selected third row; persisted and selection cleared.
        app.perform(Action::SelectServer(2));
        app.perform(Action::RemoveServer);
        assert_eq!(app.servers.len(), 2);
        assert_eq!(app.selected_server, None);
        assert_eq!(app.server_form, ServerForm::default());
        assert_eq!(servers::load_servers(&path).entries.len(), 2);
        // Removing with nothing selected is a no-op.
        app.perform(Action::RemoveServer);
        assert_eq!(app.servers.len(), 2);
    }

    #[test]
    fn version_picker_lists_installed_dirs_selects_and_cycles_persisting_config() {
        let root = TempRoot::new("versions");
        let paths = test_paths(&root.0);
        let mc = root.0.join("mc");
        for id in ["1.8.9", "1.12.2"] {
            let dir = mc.join("versions").join(id);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(format!("{id}.json")), b"{}").unwrap();
        }
        std::fs::create_dir_all(mc.join("versions").join("no-json")).unwrap();

        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        app.rescan_versions_from(&mc);
        assert_eq!(app.installed_versions, vec!["1.8.9", "1.12.2"]);
        assert_eq!(app.versions, vec!["1.8.9", "1.12.2"]);

        // Home chip opens the dropdown; selecting updates config + launcher.json.
        app.perform(Action::VersionChip);
        assert!(app.version_menu_open);
        app.perform(Action::SelectVersion(1));
        assert!(!app.version_menu_open);
        assert_eq!(app.config.version_id, "1.12.2");
        assert_eq!(
            GuiConfig::load(&paths.own, &paths.lunar_settings).version_id,
            "1.12.2"
        );
        assert_eq!(app.status_tone, Tone::Ok);
        assert_eq!(app.versions, vec!["1.8.9", "1.12.2"]);

        // Settings stepper cycles with wrap-around; configured version stays listed even if
        // it is not installed under .minecraft.
        app.perform(Action::VersionNext);
        assert_eq!(app.config.version_id, "1.8.9");
        app.perform(Action::VersionPrev);
        assert_eq!(app.config.version_id, "1.12.2");
        app.perform(Action::DismissVersionMenu);
        app.perform(Action::VersionChip);
        app.perform(Action::DismissVersionMenu);
        assert!(!app.version_menu_open);

        app.config.version_id = "1.20.1".to_string();
        app.rescan_versions();
        assert_eq!(app.installed_versions, vec!["1.8.9", "1.12.2"]);
        assert_eq!(app.versions, vec!["1.8.9", "1.12.2", "1.20.1"]);
        // Selecting an out-of-range index is a safe no-op.
        app.perform(Action::VersionChip);
        app.perform(Action::SelectVersion(99));
        assert_eq!(app.config.version_id, "1.20.1");

        // Empty .minecraft still shows the configured default 1.8.9.
        app.config.version_id = "1.8.9".to_string();
        app.rescan_versions_from(&root.0.join("empty-mc"));
        assert!(app.installed_versions.is_empty());
        assert_eq!(app.versions, vec!["1.8.9"]);
        assert!(app.installed_versions.iter().all(|v| v != "no-json"));
    }

    #[test]
    fn accounts_drawer_scrolls_when_rows_overflow() {
        let (_root, _paths, mut app) = fresh_app("drawer-scroll");
        app.perform(Action::AccountChip);
        // Opening the drawer reloads from the (missing) Lunar store; inject the rows after.
        app.accounts = (0..12).map(fake_summary).collect();
        app.accounts_error = None;
        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        app.paint(&mut r, 1120, 720);
        assert!(app.accounts_scroll_max > 0, "12 rows must overflow the drawer");
        assert_eq!(app.accounts_scroll, 0);
        assert!(app.on_mouse_wheel(-120));
        app.paint(&mut r, 1120, 720);
        assert_eq!(app.accounts_scroll, ACCOUNTS_SCROLL_STEP);
        for _ in 0..40 {
            app.on_mouse_wheel(-120);
        }
        assert_eq!(app.accounts_scroll, app.accounts_scroll_max, "wheel clamps at the end");
        app.paint(&mut r, 1120, 720);
        assert!(app.on_mouse_wheel(120));
        assert_eq!(app.accounts_scroll, app.accounts_scroll_max - ACCOUNTS_SCROLL_STEP);
    }

    fn fake_ping(host: &str, port: u16, _timeout: Duration) -> Result<ServerStatus, String> {
        Ok(ServerStatus {
            version_name: "1.8.9".to_string(),
            protocol: servers::PROTOCOL_1_8_9,
            players_online: 3,
            players_max: 20,
            motd: format!("{host}:{port}"),
            latency_ms: 7,
            ..Default::default()
        })
    }

    fn wait_for_pings(app: &mut App) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.ping_is_busy() {
            assert!(Instant::now() < deadline, "ping thread did not finish");
            app.drain_pings();
            thread::sleep(Duration::from_millis(2));
        }
        app.drain_pings();
    }

    #[test]
    fn ping_actions_cache_results_and_invalidate_on_save_and_remove() {
        let (_root, _paths, mut app) = fresh_app("ping-actions");
        app.ping_fn = fake_ping;
        app.perform(Action::Nav(Screen::Servers));
        let first = app.servers[0].clone();
        assert_eq!(app.ping_cache.state(&first), PingState::Idle);

        app.perform(Action::PingServer(0));
        assert!(app.ping_cache.state(&first).is_pinging());
        assert!(app.needs_pulse_timer(), "an in-flight ping keeps the timer alive");
        // One ping per row: a second click does not spawn a second thread.
        app.perform(Action::PingServer(0));
        assert_eq!(app.ping_handles.len(), 1);
        wait_for_pings(&mut app);
        assert!(matches!(
            app.ping_cache.state(&first),
            PingState::Online(status) if status.players_online == 3
        ));

        // Ping all covers every saved row.
        app.perform(Action::RefreshServerPings);
        assert_eq!(app.ping_handles.len(), app.servers.len());
        wait_for_pings(&mut app);
        assert!(app.servers.iter().all(|entry| matches!(
            app.ping_cache.state(entry),
            PingState::Online(_)
        )));

        // Saving a row drops its cached result.
        app.perform(Action::SelectServer(0));
        app.server_form.address = "changed.example.net".to_string();
        app.perform(Action::SaveServer);
        assert_eq!(app.ping_cache.state(&first), PingState::Idle);

        // Removing a row drops its cached result too.
        let second = app.servers[1].clone();
        app.perform(Action::PingServer(1));
        wait_for_pings(&mut app);
        assert!(matches!(app.ping_cache.state(&second), PingState::Online(_)));
        app.perform(Action::SelectServer(1));
        app.perform(Action::RemoveServer);
        assert_eq!(app.ping_cache.state(&second), PingState::Idle);
    }

    #[test]
    fn server_search_sort_and_context_menu_actions() {
        let (_root, _paths, mut app) = fresh_app("server-menu");
        app.screen = Screen::Servers;
        app.ping_fn = fake_ping;
        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        fn has(app: &App, f: impl Fn(&Action) -> bool) -> bool {
            app.hits.iter().any(|hit| f(&hit.action))
        }

        app.paint(&mut r, 1120, 720);
        assert!(has(&app, |a| matches!(a, Action::FocusField(Field::ServerSearch))));
        assert!(has(&app, |a| matches!(a, Action::CycleServerSort)));
        assert!(has(&app, |a| matches!(a, Action::PingServer(0))));

        // The Apps key opens the row menu for the first visible row.
        assert!(app.on_key_down(0x5D));
        assert_eq!(app.server_menu.map(|menu| menu.index), Some(0));
        app.paint(&mut r, 1120, 720);
        for expected in [
            Action::ServerMenuJoin(0),
            Action::ServerMenuEdit(0),
            Action::ServerMenuRemove(0),
            Action::ServerMenuRefresh(0),
        ] {
            assert!(has(&app, |a| *a == expected), "{expected:?}");
        }
        // Escape closes the menu before anything else.
        assert!(app.on_key_down(0x1B));
        assert!(app.server_menu.is_none());

        // The right-click entry point (once win32 forwards it) opens the same menu.
        let row = app.server_row_rects[0].1;
        assert!(app.on_right_mouse_up(row.x + m_px(&r, 4), row.y + m_px(&r, 4)));
        assert_eq!(app.server_menu.map(|menu| menu.index), Some(0));

        // Edit targets the form, refresh pings through the worker.
        app.perform(Action::ServerMenuEdit(0));
        assert_eq!(app.focus, Some(Field::ServerName));
        assert_eq!(app.server_form.name, "Hypixel");
        app.perform(Action::ServerMenuRefresh(0));
        wait_for_pings(&mut app);
        let first = app.servers[0].clone();
        assert!(matches!(app.ping_cache.state(&first), PingState::Online(_)));
        assert!(app.ping_cache.last_ping(&first).is_some(), "last ping time recorded");

        // Search narrows the painted rows; the sort cycle resets to the top.
        app.server_search = "astral".into();
        app.paint(&mut r, 1120, 720);
        assert_eq!(app.server_row_rects.len(), 1);
        assert_eq!(app.server_row_rects[0].0, 1);
        app.perform(Action::CycleServerSort);
        assert_eq!(app.server_sort, servers::ServerSort::Name);
        assert_eq!(app.server_scroll, 0);
        app.server_search.clear();

        // Remove through the menu selects the row first, then deletes it.
        let len = app.servers.len();
        app.perform(Action::ServerMenuRemove(1));
        assert_eq!(app.servers.len(), len - 1);
        assert_eq!(app.selected_server, None);
    }

    /// DIP helper for tests that click inside a painted rectangle.
    fn m_px(r: &Renderer, dip: i32) -> i32 {
        r.metrics().px(dip)
    }

    #[test]
    fn paint_servers_draws_online_motd_and_favicon_fallback() {
        let (_root, _paths, mut app) = fresh_app("server-motd");
        let entry = app.servers[0].clone();
        app.ping_cache.store(
            &entry,
            Ok(ServerStatus {
                motd: "Hi there\nsecond line".into(),
                motd_raw: "§aHi §lthere\n§csecond line".into(),
                players_online: 7,
                players_max: 42,
                latency_ms: 42,
                version_name: "1.8.9".into(),
                favicon: None,
                ..Default::default()
            }),
        );
        app.screen = Screen::Servers;
        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        app.paint(&mut r, 1120, 720);
        let key = entry.address_label().to_ascii_lowercase();
        assert_eq!(app.favicon_cache.get(&key), Some(&None), "no favicon caches the fallback");
        assert_eq!(app.server_row_rects.len(), 2);

        // A junk favicon also falls back instead of panicking.
        app.favicon_cache.clear();
        app.ping_cache.store(
            &entry,
            Ok(ServerStatus { favicon: Some("data:image/png;base64,!!!!".into()), ..Default::default() }),
        );
        app.paint(&mut r, 1120, 720);
        assert_eq!(app.favicon_cache.get(&key), Some(&None));
    }

    #[test]
    fn paint_registers_profile_and_server_management_actions() {
        let root = TempRoot::new("paint-actions");
        let paths = test_paths(&root.0);
        let game = profiles::game_settings_dir(&paths.lunar_dir);
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(
            game.join("profile_manager.json"),
            serde_json::to_vec(&serde_json::json!([
                {"name": "Default", "displayName": "Default", "default": true, "active": true},
                {"name": "Arena PvP", "displayName": "Arena PvP", "iconName": "crossed-swords"}
            ]))
            .unwrap(),
        )
        .unwrap();
        let mut app = App::new(GuiConfig::load(&paths.own, &paths.lunar_settings), paths.clone());
        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        fn has(app: &App, f: impl Fn(&Action) -> bool) -> bool {
            app.hits.iter().any(|hit| f(&hit.action))
        }

        app.screen = Screen::Profiles;
        app.selected_profile = Some(1);
        app.paint(&mut r, 1120, 720);
        assert!(has(&app, |a| matches!(a, Action::CreateProfile)));
        assert!(has(&app, |a| matches!(a, Action::DuplicateProfile(1))));
        assert!(has(&app, |a| matches!(a, Action::RenameProfile(1))));
        assert!(has(&app, |a| matches!(a, Action::DeleteProfile(1))));
        assert!(has(&app, |a| matches!(a, Action::SetProfileIcon(1, _, _))));
        assert!(has(&app, |a| matches!(a, Action::SelectProfileSettingFile(_))));
        assert!(has(&app, |a| matches!(a, Action::EditProfileSetting(1, _, _, _))));

        // Default keeps Rename/Delete off the hit table.
        app.selected_profile = Some(0);
        app.paint(&mut r, 1120, 720);
        assert!(!has(&app, |a| matches!(a, Action::RenameProfile(0))));
        assert!(!has(&app, |a| matches!(a, Action::DeleteProfile(0))));

        app.screen = Screen::Servers;
        app.paint(&mut r, 1120, 720);
        assert!(has(&app, |a| matches!(a, Action::PingServer(0))));
        assert!(has(&app, |a| matches!(a, Action::RefreshServerPings)));
    }

    #[test]
    fn paint_smoke_day4_with_fixtures_and_small_window() {
        let root = TempRoot::new("paint-day4");
        let paths = test_paths(&root.0);
        write_accounts_fixture(&paths, Some(LOCAL_A), "2026-12-18T05:36:38.503Z", "2026-12-17T22:04:26.002Z");
        let game = profiles::game_settings_dir(&paths.lunar_dir);
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(
            game.join("profile_manager.json"),
            serde_json::to_vec(&serde_json::json!([
                {"name": "Default", "displayName": "Default", "default": true, "active": true},
                {"name": "Arena PvP", "displayName": "Arena PvP", "iconName": "crossed-swords"}
            ]))
            .unwrap(),
        )
        .unwrap();
        std::fs::create_dir_all(game.join("Arena PvP").join("mods")).unwrap();
        std::fs::write(game.join("Arena PvP").join("mods.json"), br#"{"FPS":{"enabled":true}}"#).unwrap();
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        let Ok(mut small) = Renderer::new(940, 620, 96) else {
            return;
        };

        // Drawer open with rows, notice, restart warning and offline typing.
        app.perform(Action::AccountChip);
        app.perform(Action::SwitchAccount(index_of(&app, "Beta")));
        app.accounts_restart_note = Some("Lunar Client is running (pid 4321). Restart Lunar for the new active account to take effect.".into());
        app.perform(Action::FocusField(Field::OfflineName));
        app.on_char('A' as u32);
        app.load_servers_initial();
        app.paint(&mut r, 1120, 720);
        app.paint(&mut small, 940, 620);
        // Hover over a drawer field gives the I-beam cursor via hit testing.
        app.paint(&mut r, 1120, 720);
        let field_hit = app
            .hits
            .iter()
            .find(|h| matches!(h.action, Action::FocusField(Field::OfflineName)))
            .map(|h| (h.rect.x + h.rect.w / 2, h.rect.y + h.rect.h / 2));
        if let Some((x, y)) = field_hit {
            app.on_mouse_move(x, y);
            assert_eq!(app.cursor_style(), CursorStyle::IBeam);
        }
        app.perform(Action::CloseDrawer);

        // Profiles with data, selected second profile.
        app.perform(Action::Nav(Screen::Profiles));
        app.perform(Action::SelectProfile(1));
        app.paint(&mut r, 1120, 720);
        app.paint(&mut small, 940, 620);

        // Servers with data, selected row + form fields + error line.
        app.perform(Action::Nav(Screen::Servers));
        app.perform(Action::SelectServer(0));
        app.servers_error = Some("example error line".into());
        app.perform(Action::FocusField(Field::ServerAddress));
        app.paint(&mut r, 1120, 720);
        app.paint(&mut small, 940, 620);

        // Empty states.
        let (_root2, _paths2, mut empty) = fresh_app("paint-day4-empty");
        for screen in [Screen::Profiles, Screen::Servers] {
            empty.screen = screen;
            empty.paint(&mut r, 1120, 720);
            empty.paint(&mut small, 940, 620);
        }
        empty.perform(Action::AccountChip);
        empty.paint(&mut r, 1120, 720);

        // Home with version menu open and non-installed version current.
        app.perform(Action::Nav(Screen::Home));
        app.config.version_id = "1.20.1".into();
        app.rescan_versions_from(&root.0.join("mc"));
        app.perform(Action::VersionChip);
        app.paint(&mut r, 1120, 720);
        app.paint(&mut small, 940, 620);
        // Settings with version row.
        app.perform(Action::Nav(Screen::Settings));
        app.paint(&mut r, 1120, 720);
        app.paint(&mut small, 940, 620);
    }

    #[test]
    fn deeplink_play_prefills_home_quickplay_and_launch_uses_it() {
        let (_root, _paths, mut app) = fresh_app("deeplink-play");
        app.apply_deeplink_arg("ojbs://play?server=mc.example.net:25566");
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(
            app.quickplay,
            Some(ServerAddress {
                host: "mc.example.net".to_string(),
                port: 25566
            })
        );
        assert_eq!(app.server_form.address, "mc.example.net");
        assert_eq!(app.server_form.port, "25566");
        let (tone, notice) = app.deeplink_notice.clone().unwrap();
        assert_eq!(tone, Tone::Ok);
        assert!(notice.contains("join mc.example.net:25566"), "{notice}");
        assert!(notice.contains("--server mc.example.net --port 25566"), "{notice}");

        // The Home play button now appends exactly those quickplay args.
        app.perform(Action::Play);
        let ops = app.take_external();
        match ops.as_slice() {
            [External::StartLaunch(job)] => assert_eq!(
                job.extra_game_args,
                vec!["--server", "mc.example.net", "--port", "25566"]
            ),
            other => panic!("expected StartLaunch, got {other:?}"),
        }

        // Absent port defaults to 25565 and re-prefills the form.
        app.apply_deeplink_arg("ojbs://play?server=localhost");
        assert_eq!(app.quickplay.as_ref().unwrap().port, deeplink::DEFAULT_PORT);
        assert_eq!(app.server_form.port, "25565");

        // The banner paints on Home without panicking.
        if let Ok(mut r) = Renderer::new(1120, 720, 96) {
            app.paint(&mut r, 1120, 720);
        }
    }

    #[test]
    fn deeplink_launch_selects_the_profile_in_the_profiles_tab() {
        let root = TempRoot::new("deeplink-launch");
        let paths = test_paths(&root.0);
        let game = profiles::game_settings_dir(&paths.lunar_dir);
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(
            game.join("profile_manager.json"),
            serde_json::to_vec(&serde_json::json!([
                {"name": "Default", "displayName": "Default", "default": true, "active": true},
                {"name": "Arena PvP", "displayName": "Arena PvP"}
            ]))
            .unwrap(),
        )
        .unwrap();
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        app.apply_deeplink_arg("ojbs://launch?profile=Arena%20PvP");
        assert_eq!(app.config.profile_name, "Arena PvP");
        assert_eq!(app.selected_profile, Some(1));
        assert_eq!(app.profiles[1].entry.name, "Arena PvP");
        assert_eq!(app.screen, Screen::Home);
        let (tone, notice) = app.deeplink_notice.clone().unwrap();
        assert_eq!(tone, Tone::Info);
        assert!(notice.contains("Arena PvP"), "{notice}");
        assert_eq!(
            GuiConfig::load(&paths.own, &paths.lunar_settings).profile_name,
            "Arena PvP",
            "the profile choice is persisted"
        );
    }

    #[test]
    fn invalid_deeplink_shows_an_error_banner_and_never_panics() {
        let (_root, _paths, mut app) = fresh_app("deeplink-bad");
        for raw in [
            "ojbs://play?server=bad host",
            "ojbs://join?server=x",
            "ojbs://launch?profile=../evil",
            "https://example.net",
            "not a link at all",
        ] {
            app.apply_deeplink_arg(raw);
            let (tone, notice) = app.deeplink_notice.clone().unwrap();
            assert_eq!(tone, Tone::Error, "{raw}");
            assert!(notice.starts_with("Invalid ojbs:// link"), "{raw}: {notice}");
            assert_eq!(app.status_tone, Tone::Error);
            assert_eq!(app.screen, Screen::Home);
        }
        assert!(app.quickplay.is_none());
        if let Ok(mut r) = Renderer::new(1120, 720, 96) {
            app.paint(&mut r, 1120, 720);
        }
    }

    #[test]
    fn update_check_and_apply_use_manifest_and_source_from_config() {
        let root = TempRoot::new("updates");
        let paths = test_paths(&root.0);
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        let install = root.0.join("install");
        std::fs::create_dir_all(&install).unwrap();
        app.config.install_dir = install.display().to_string();
        assert_eq!(app.install_root(), install);
        assert_eq!(app.marker_path(), install.join(packaging::MARKER_FILE));

        let payload = b"new launcher binary";
        std::fs::create_dir_all(root.0.join("staged").join("bin")).unwrap();
        std::fs::write(root.0.join("staged").join("bin").join("ojbs-launch.exe"), payload).unwrap();
        let manifest = serde_json::json!({
            "version": "0.2.0",
            "min_version": "0.0.0",
            "files": [{
                "path": "bin/ojbs-launch.exe",
                "sha256": updater::sha256_hex(payload),
                "size": payload.len(),
            }]
        });
        let manifest_path = root.0.join("update.json");
        std::fs::write(&manifest_path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
        app.config.update_manifest_path = manifest_path.display().to_string();
        app.config.update_source_dir = root.0.join("staged").display().to_string();

        // No marker: everything is new.
        app.perform(Action::CheckUpdates);
        assert_eq!(app.status_tone, Tone::Info, "{}", app.status);
        assert!(app.status.contains("1 file(s)"), "{}", app.status);
        assert_eq!(app.update_plan.as_ref().unwrap().downloads.len(), 1);

        // Apply copies the verified payload and writes the marker.
        app.perform(Action::ApplyUpdate);
        assert_eq!(app.status_tone, Tone::Ok, "{}", app.status);
        assert_eq!(
            std::fs::read(install.join("bin").join("ojbs-launch.exe")).unwrap(),
            payload
        );
        assert_eq!(app.marker_version.as_deref(), Some("0.2.0"));
        assert!(app.update_plan.is_none());

        // Re-check is up to date.
        app.perform(Action::CheckUpdates);
        assert_eq!(app.status_tone, Tone::Ok, "{}", app.status);
        assert!(app.status.contains("Up to date"), "{}", app.status);

        // A manifest with a higher min_version blocks the plan.
        let blocked = serde_json::json!({
            "version": "0.3.0",
            "min_version": "9.0.0",
            "files": []
        });
        std::fs::write(&manifest_path, serde_json::to_vec_pretty(&blocked).unwrap()).unwrap();
        app.perform(Action::CheckUpdates);
        assert_eq!(app.status_tone, Tone::Error, "{}", app.status);
        assert!(app.status.contains("blocked"), "{}", app.status);

        // Missing manifest path is a warning, not a panic.
        app.config.update_manifest_path.clear();
        app.perform(Action::CheckUpdates);
        assert_eq!(app.status_tone, Tone::Warn);
        assert!(app.update_plan.is_none());
    }

    #[test]
    fn home_cards_register_join_and_nav_actions_above_the_row() {
        let (_root, _paths, mut app) = fresh_app("home-hits");
        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        app.screen = Screen::Home;
        app.paint(&mut r, 1120, 720);
        // The Join button is registered after its row, so it wins the hit test.
        let join = app
            .hits
            .iter()
            .rev()
            .find(|h| matches!(h.action, Action::JoinServer(0)))
            .map(|h| (h.rect.x + h.rect.w / 2, h.rect.y + h.rect.h / 2));
        assert!(join.is_some(), "Home servers card offers a quick join");
        if let Some((x, y)) = join {
            assert_eq!(app.action_at(x, y), Some(Action::JoinServer(0)));
        }
        // Hero keeps the version chip anchor and the Play action.
        assert!(app.version_chip_rect.is_some());
        assert!(app.hits.iter().any(|h| h.action == Action::Play));
    }

    #[test]
    fn home_bands_keep_hero_cards_and_footer_ordered() {
        let m = Metrics::new(96);
        let inner = Rect::new(0, 0, 864, 628);
        let full = home_bands(inner, 0, m).expect("default Home lays out");
        assert_eq!(full.hero, Rect::new(0, 0, 864, 336));
        let cards = full.cards.expect("default Home has the card row");
        assert_eq!(cards.y, full.hero.bottom() + m.px(theme::CARD_GAP));
        assert!(full.footer.y >= cards.bottom() + m.px(theme::CARD_GAP));
        assert_eq!(full.footer.bottom(), inner.bottom());

        // The 940x620 floor keeps both bands, just shorter.
        let small = home_bands(Rect::new(0, 0, 684, 528), 0, m).expect("small Home lays out");
        assert_eq!(small.hero.h, 264);
        assert!(small.cards.is_some());

        // A short window drops the cards instead of squeezing the launch hero.
        let tight = home_bands(Rect::new(0, 0, 400, 220), 0, m).expect("tight Home keeps hero");
        assert!(tight.cards.is_none());
        assert_eq!(tight.hero.h, 131);

        // Degenerate sizes paint nothing.
        assert!(home_bands(Rect::new(0, 0, 319, 300), 0, m).is_none());
        assert!(home_bands(Rect::new(0, 0, 400, 219), 0, m).is_none());
    }

    #[test]
    fn home_quick_links_map_to_existing_navigation_actions() {
        assert_eq!(
            HOME_QUICK_LINKS,
            [Screen::Servers, Screen::Profiles, Screen::Settings]
        );
        assert_eq!(
            home_quick_link_action(Screen::Servers),
            Action::Nav(Screen::Servers)
        );
        assert_eq!(
            home_quick_link_action(Screen::Profiles),
            Action::Nav(Screen::Profiles)
        );
        assert_eq!(home_quick_link_action(Screen::Settings), Action::GoSettings);
    }

    #[test]
    fn home_hero_registers_account_play_and_both_selector_chips() {
        let (_root, _paths, mut app) = fresh_app("home-lunar-hero");
        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        app.paint(&mut r, 1120, 720);
        assert!(app.version_chip_rect.is_some(), "version chip anchored");
        assert!(app.profile_chip_rect.is_some(), "profile chip anchored");
        for expected in [
            Action::Play,
            Action::VersionChip,
            Action::ProfileChip,
            Action::AccountChip,
            Action::Nav(Screen::Servers),
            Action::Nav(Screen::Profiles),
            Action::GoSettings,
        ] {
            assert!(
                app.hits.iter().any(|h| h.action == expected),
                "missing {expected:?}"
            );
        }
        // The account widget and the top-right chip both open the drawer.
        assert!(app.hits.iter().filter(|h| h.action == Action::AccountChip).count() >= 2);
    }

    #[test]
    fn home_profile_chip_opens_a_selector_that_commits_through_use_profile() {
        let root = TempRoot::new("home-profile-menu");
        let paths = test_paths(&root.0);
        let game = profiles::game_settings_dir(&paths.lunar_dir);
        std::fs::create_dir_all(game.join("Default")).unwrap();
        std::fs::create_dir_all(game.join("Arena PvP")).unwrap();
        std::fs::write(
            game.join("profile_manager.json"),
            serde_json::to_vec(&serde_json::json!([
                {"name": "Default", "displayName": "Default", "default": true, "active": true},
                {"name": "Arena PvP", "displayName": "Arena PvP", "iconName": "crossed-swords"}
            ]))
            .unwrap(),
        )
        .unwrap();
        let mut app = App::new(GuiConfig::load(&paths.own, &paths.lunar_settings), paths.clone());
        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        app.paint(&mut r, 1120, 720);
        app.perform(Action::ProfileChip);
        assert!(app.profile_menu_open);
        app.paint(&mut r, 1120, 720);
        let row = app
            .hits
            .iter()
            .rev()
            .find(|h| h.action == Action::UseProfile(1))
            .map(|h| (h.rect.x + h.rect.w / 2, h.rect.y + h.rect.h / 2));
        let (x, y) = row.expect("profile menu lists Arena PvP");
        assert_eq!(app.action_at(x, y), Some(Action::UseProfile(1)));
        app.perform(Action::UseProfile(1));
        assert_eq!(app.config.profile_name, "Arena PvP");
        assert!(!app.profile_menu_open, "choosing a profile closes the menu");
    }

    #[test]
    fn home_news_is_live_from_ping_cache_and_clearly_static_without_it() {
        let (_root, _paths, mut app) = fresh_app("home-news");
        let (live, lines) = app.home_news_lines();
        assert!(!live);
        assert!(lines[0].contains("Live server feed idle"), "{lines:?}");
        assert!(lines[1].contains("Ping from the Servers tab"));

        let entry = app.servers[0].clone();
        app.ping_cache.store(
            &entry,
            Ok(ServerStatus {
                motd: "Welcome home".to_string(),
                players_online: 12,
                players_max: 100,
                latency_ms: 42,
                ..Default::default()
            }),
        );
        let (live, lines) = app.home_news_lines();
        assert!(live);
        assert!(lines[0].contains("Welcome home"), "{lines:?}");
        assert!(lines[0].contains("12/100"), "{lines:?}");
    }

    #[test]
    fn home_account_widget_uses_lunar_row_name_type_and_offline_state() {
        let (_root, _paths, mut app) = fresh_app("home-account-widget");
        app.config.account.mode = "offline".to_string();
        app.config.account.offline_name = "steve".to_string();
        assert_eq!(app.home_account_rank(), "OFFLINE");
        assert_eq!(app.home_avatar_glyph(), "S");

        app.config.account.mode = "lunar".to_string();
        let mut summary = fake_summary(1);
        summary.name = "Tester".to_string();
        summary.label = "Tester".to_string();
        summary.active = true;
        summary.metadata = Some(AccountMetadata::default().with_rank(Rank {
            id: "PLUS".to_string(),
            name: "Plus".to_string(),
            color_hex: "#55FFFF".to_string(),
        }));
        app.accounts = vec![summary];
        assert_eq!(app.home_account_rank(), "PLUS");
        assert_eq!(app.home_avatar_glyph(), "T");
        assert_eq!(app.active_account_label(), "Tester");
    }

    #[test]
    fn home_hero_split_keeps_friends_pane_right_only_when_wide() {
        let m = Metrics::new(96);
        let wide = Rect::new(0, 0, 1072, 340);
        let (launch, friends) = home_hero_split(wide, m);
        let friends = friends.expect("wide Home has the friends pane");
        assert_eq!(friends.w, HOME_FRIENDS_W);
        assert_eq!(friends.right(), wide.right());
        assert_eq!(friends.h, wide.h);
        assert_eq!(launch.right() + theme::CARD_GAP, friends.x);
        assert_eq!(launch.h, wide.h);

        // Below the width floor the hero keeps the whole row, as before.
        let narrow = Rect::new(0, 0, 892, 340);
        let (launch, friends) = home_hero_split(narrow, m);
        assert!(friends.is_none());
        assert_eq!(launch, narrow);

        // A short row drops the pane too: the launch band needs the height.
        assert!(home_hero_split(Rect::new(0, 0, 1072, 200), m).1.is_none());
    }

    #[test]
    fn home_running_pill_tracks_the_launch_worker_state() {
        let (_root, _paths, mut app) = fresh_app("home-pill");
        app.config.version_id = "1.8.9".to_string();
        assert!(app.running_pill_text().is_none(), "idle Home has no pill");

        app.launch = LaunchState::Running {
            pid: 4242,
            java: "java.exe".to_string(),
            started: Instant::now(),
        };
        let (label, dot) = app.running_pill_text().expect("running has a pill");
        assert!(label.contains("1 instance running"), "{label}");
        assert!(label.contains("Minecraft 1.8.9"), "{label}");
        assert!(label.contains("pid 4242"), "{label}");
        assert_eq!(dot, theme::SUCCESS);

        app.launch = LaunchState::Exiting {
            pid: 4242,
            started: Instant::now(),
        };
        let (label, dot) = app.running_pill_text().expect("exiting has a pill");
        assert!(label.contains("stopping"), "{label}");
        assert_eq!(dot, theme::WARNING);

        // Plural wording and the session clock come from the same helper.
        assert_eq!(
            running_pill_label(2, "1.8.9", 65, 7, false),
            "2 instances running · Minecraft 1.8.9 · 01:05 · pid 7"
        );

        // The painted pill is centred, pill-shaped and opens Logs.
        let m = Metrics::new(96);
        let band = Rect::new(24, 64, 1072, RUNNING_PILL_H);
        let rect = running_pill_rect(band, m, 300);
        assert_eq!(rect.h, RUNNING_PILL_H);
        assert_eq!(rect.h / 2, RUNNING_PILL_RADIUS);
        assert_eq!(rect.w, 36 + 300 + 20);
        assert_eq!(rect.x + rect.w / 2, band.x + band.w / 2);

        app.launch = LaunchState::Running {
            pid: 4242,
            java: "java.exe".to_string(),
            started: Instant::now(),
        };
        if let Ok(mut r) = Renderer::new(1120, 720, 96) {
            app.paint(&mut r, 1120, 720);
            assert!(
                app.hits.iter().any(|h| h.action == Action::Nav(Screen::Logs)),
                "the pill opens the Logs tab"
            );
        }
    }

    #[test]
    fn home_news_feed_reads_local_json_and_labels_the_static_fallback() {
        let (root, paths, mut app) = fresh_app("home-news-json");
        assert!(app.home_news.is_empty());
        assert_eq!(app.home_news_tag(), "STATIC PREVIEW");
        let (live, lines) = app.home_news_lines();
        assert!(!live);
        assert!(!lines.is_empty());

        std::fs::create_dir_all(&paths.data_dir).unwrap();
        let path = paths.data_dir.join(HOME_NEWS_FILE);
        std::fs::write(
            &path,
            serde_json::to_vec(&serde_json::json!({
                "posts": [
                    {"title": "Patch lands", "body": "OptiFine defaults refreshed.", "tag": "release"},
                    {"title": "Second post"},
                    {"body": "no title, skipped"},
                ]
            }))
            .unwrap(),
        )
        .unwrap();
        app.reload_news();
        assert_eq!(app.home_news.len(), 2, "{:?}", app.home_news);
        assert_eq!(app.home_news[0].tag, "release");
        assert_eq!(app.home_news[1].title, "Second post");
        assert_eq!(app.home_news_tag(), "NEWS.JSON");

        // Every field is capped before it reaches the card.
        let long = "x".repeat(NEWS_TITLE_MAX + 40);
        let parsed =
            parse_news_posts(&serde_json::json!([{"title": long, "body": "y".repeat(500)}])).unwrap();
        assert_eq!(parsed[0].title.chars().count(), NEWS_TITLE_MAX + 1);
        assert_eq!(parsed[0].body.chars().count(), NEWS_BODY_MAX + 1);

        // A malformed file is labelled, not hidden: error tag, static lines stay.
        std::fs::write(&path, b"{not json").unwrap();
        app.reload_news();
        assert!(app.home_news.is_empty());
        assert!(app.home_news_error.is_some());
        assert_eq!(app.home_news_tag(), "NEWS ERROR");
        assert!(!app.home_news_lines().1.is_empty());

        // Deleting the file returns to the plain labelled preview.
        std::fs::remove_file(&path).unwrap();
        app.reload_news();
        assert!(app.home_news_error.is_none());
        assert_eq!(app.home_news_tag(), "STATIC PREVIEW");
        let _ = root;
    }

    #[test]
    fn home_quick_play_carousel_windows_saved_servers() {
        let (_root, _paths, mut app) = fresh_app("home-carousel");
        for i in 0..5 {
            app.servers.push(ServerEntry {
                name: format!("Extra {i}"),
                address: format!("extra{i}.example.net"),
                ..Default::default()
            });
        }
        let len = app.servers.len();
        assert!(len >= 5);

        // Pure page maths: whole pages, wrap-around, page alignment.
        assert_eq!(carousel_step(0, 5, 2, 1), 2);
        assert_eq!(carousel_step(2, 5, 2, 1), 4);
        assert_eq!(carousel_step(4, 5, 2, 1), 0);
        assert_eq!(carousel_step(0, 5, 2, -1), 4);
        // An unaligned start still steps from the page it sits on.
        assert_eq!(carousel_step(3, 5, 2, 1), 4);
        assert_eq!(carousel_step(0, 0, 2, 1), 0);

        // Actions move by the page the last paint could show.
        app.carousel_visible = 2;
        app.home_carousel = 0;
        app.perform(Action::CarouselNext);
        assert_eq!(app.home_carousel, 2);
        app.perform(Action::CarouselNext);
        assert_eq!(app.home_carousel, 4);
        app.perform(Action::CarouselPrev);
        assert_eq!(app.home_carousel, 2);

        // Page 0 still registers the first tile's quick join.
        app.home_carousel = 0;
        if let Ok(mut r) = Renderer::new(1120, 720, 96) {
            app.paint(&mut r, 1120, 720);
            assert!(
                app.hits.iter().any(|h| matches!(h.action, Action::JoinServer(0))),
                "the carousel's first tile offers a quick join"
            );
            assert!(
                app.hits.iter().any(|h| h.action == Action::QuickPlayTile(0)),
                "the carousel's first tile opens that saved server"
            );
            assert!(
                app.hits.iter().any(|h| h.action == Action::CarouselNext),
                "the carousel has a next arrow"
            );
        }

        app.perform(Action::QuickPlayTile(1));
        assert_eq!(app.screen, Screen::Servers);
        assert_eq!(app.selected_server, Some(1));
    }

    #[test]
    fn home_friends_pane_reads_the_social_store_and_placeholders() {
        use ojbs_accounts::social_store::{Presence, StoredFriend};

        let (root, paths, mut app) = fresh_app("home-friends");
        assert!(app.social_reachable, "a missing store is a fresh one");
        let rows = app.friend_rows();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row.placeholder), "{rows:?}");

        std::fs::create_dir_all(&paths.data_dir).unwrap();
        let mut store = SocialStore::new();
        let mut offline = StoredFriend::new("uuid-offline", "Zed");
        offline.status = Presence::Offline;
        let mut online = StoredFriend::new("uuid-online", "Alex");
        online.status = Presence::Online;
        store.friends.push(offline);
        store.friends.push(online);
        store.save(&paths.data_dir.join(HOME_SOCIAL_FILE)).unwrap();

        app.reload_social();
        assert_eq!(app.home_friends.len(), 2);
        assert_eq!(app.home_friends[0].name, "Alex", "online friends sort first");
        assert!(app.home_friends[0].online);
        assert!(!app.home_friends[1].online);
        assert!(!app.friend_rows()[0].placeholder);

        if let Ok(mut r) = Renderer::new(1120, 720, 96) {
            app.paint(&mut r, 1120, 720);
            assert!(
                app.hits
                    .iter()
                    .any(|h| h.action == Action::RailUnavailable(RailEntry::Satellite)),
                "the pane's add-friend action is registered"
            );
        }
        let _ = root;
    }
}
