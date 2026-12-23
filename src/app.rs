//! Top-level application state machine for WinBlast0 (toolkit-neutral; driven by the Slint UI).
//!
//! Manages navigation between Easy and Advanced modes, orchestrates background
//! workers via injected [`SystemBackend`], tracks live mutations in SQLite WAL
//! [`StateLedger`], and maintains reactive state for the Slint views.

#[path = "app_dns.rs"]
pub mod dns;
#[path = "app_profiles.rs"]
pub mod profiles;
#[path = "app_wintune.rs"]
pub mod wintune;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use crate::backup::profile_io::{export_profile_with_settings, import_profile_with_settings};
use crate::backup::restore_point::RestorePoint;
use crate::backup::state_ledger::{LedgerEntry, StateLedger, SystemBaseline};
use crate::backend::{RealBackend, SystemBackend};
use crate::core::i18n::{I18n, Language, TextKey};
use crate::core::os_detect::WindowsInfo;
use crate::core::risk::{
    load_rules_with_fallback, FeatureInstallState, OptionalFeatureKind, RiskLevel, TweakAction,
    TweakDefinition,
};
use crate::core::status_i18n::{self, PresetKey, StatusMessageSpec};
use crate::hardware::cpu::CpuInfo;
use crate::hardware::gpu::{DetectedGpu, GpuVendor};
use crate::hardware::latency::LatencySnapshot;
use crate::hardware::monitor::SystemMetrics;
use crate::hardware::net_latency::LatencyBenchmarkSnapshot;
use crate::hardware::parking::CoreParkingState;
use crate::hardware::power::{HibernationStatus, PowerSchemeInfo};
use crate::hardware::sys_inventory::{PlatformSecurityInfo, RamDimmInfo, StorageVolumeInfo};
use crate::scanner::telemetry_scanner::{
    full_telemetry_audit_with, TelemetryAuditResult, KNOWN_TELEMETRY_SERVICES, TELEMETRY_HOSTS,
};
use crate::scanner::{
    scan_all_tweaks_parallel_with, scan_single_tweak_with, ScanResult, TweakState,
};
use crate::tools::autounattend::{generate_autounattend_xml, UnattendOptions};
use crate::tools::cleaner::{CleanExecutionReport, CleanTargetKind, CleanTargetScan};
use crate::tools::features_apps::{InstalledAppxPackage, WindowsOptionalFeature};
use crate::tools::startup::{LiveScheduledTaskInfo, LiveServiceInfo, StartupEntry};
use crate::core::theme::{ColorScheme, ThemeMode, ThemePalette};

/// Thread-safe UI wake-up hook handed to background workers (the Slint bridge wires this to
/// `slint::invoke_from_event_loop`; headless/test callers pass a no-op).
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// Toolkit-neutral single-line text buffer (replaces the Rune `TextEdit` widget state).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextEdit {
    pub text: String,
}

/// Pre-folded Advanced-Matrix query (see `AppState::tweak_matches_query`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatrixQuery {
    pub folded: String,
    pub risk: Option<RiskLevel>,
}

impl MatrixQuery {
    pub fn new(raw: &str) -> Self {
        let raw = raw.trim();
        let risk = match raw.to_ascii_lowercase().as_str() {
            "safe" => Some(RiskLevel::Safe),
            "low" => Some(RiskLevel::Low),
            "moderate" | "caution" => Some(RiskLevel::Moderate),
            "high" => Some(RiskLevel::High),
            "extreme" => Some(RiskLevel::Extreme),
            _ => None,
        };
        let folded = if raw.is_empty() { String::new() } else { I18n::fold_search_str(raw) };
        Self { folded, risk }
    }
}

/// High-level application mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Easy,
    Advanced,
}

/// Ledger rows the UI keeps (newest first); older ones stay in the database.
pub const LEDGER_PAGE: usize = 500;

/// SMART / TBW refresh interval while the Disk Health view is open.
pub const DISK_SMART_REFRESH_SECS: f64 = 60.0;

/// Active view tab in the navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    EasyDashboard,
    AdvancedMatrix,
    GpuTuning,
    HardwareView,
    PrivacyShield,
    BackupCenter,
    LatencyTester,
    CoreParking,
    CleanAndApps,
    StartupAndTasks,
    GoalPlanner,
    // v1.1.0 New Feature Views
    DriverBios,
    PerformanceTests,
    FaultDiagnostics,
    ThermalMonitor,
    DiskHealth,
    GamingStats,
    FpsBenchmark,
    NetworkDiag,
    GameProfiles,
    GameOverlay,
    GameSuitability,
    WindowsRepair,
    SupportAbout,
    GamePrerequisites,
    AutomationCenter,
    /// Settings page (checklist E4).
    Settings,
    /// Windows Setup file (autounattend.xml) tab of Backup & Undo (checklist E6).
    WindowsSetup,
    /// Windows settings with several choices (wintune).
    WinTune,
}

impl ActiveView {
    pub const ALL_VIEWS: [ActiveView; 29] = [
        ActiveView::EasyDashboard,
        ActiveView::HardwareView,
        ActiveView::DriverBios,
        ActiveView::PerformanceTests,
        ActiveView::FaultDiagnostics,
        ActiveView::LatencyTester,
        ActiveView::CoreParking,
        ActiveView::ThermalMonitor,
        ActiveView::DiskHealth,
        ActiveView::GamingStats,
        ActiveView::FpsBenchmark,
        ActiveView::NetworkDiag,
        ActiveView::AdvancedMatrix,
        ActiveView::GoalPlanner,
        ActiveView::GameProfiles,
        ActiveView::GameOverlay,
        ActiveView::GameSuitability,
        ActiveView::GamePrerequisites,
        ActiveView::AutomationCenter,
        ActiveView::CleanAndApps,
        ActiveView::StartupAndTasks,
        ActiveView::WindowsRepair,
        ActiveView::BackupCenter,
        ActiveView::GpuTuning,
        ActiveView::PrivacyShield,
        ActiveView::WindowsSetup,
        ActiveView::WinTune,
        ActiveView::Settings,
        ActiveView::SupportAbout,
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL_VIEWS.iter().position(|&v| v == self).unwrap_or(0);
        Self::ALL_VIEWS[(idx + 1) % Self::ALL_VIEWS.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL_VIEWS.iter().position(|&v| v == self).unwrap_or(0);
        if idx == 0 {
            Self::ALL_VIEWS[Self::ALL_VIEWS.len() - 1]
        } else {
            Self::ALL_VIEWS[idx - 1]
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ActiveView::EasyDashboard => "dashboard",
            ActiveView::HardwareView => "hardware",
            ActiveView::DriverBios => "driver_bios",
            ActiveView::PerformanceTests => "performance_tests",
            ActiveView::FaultDiagnostics => "fault_diagnostics",
            ActiveView::LatencyTester => "latency",
            ActiveView::CoreParking => "cpu_parking",
            ActiveView::ThermalMonitor => "thermal",
            ActiveView::DiskHealth => "disk_health",
            ActiveView::GamingStats => "gaming_stats",
            ActiveView::FpsBenchmark => "fps_benchmark",
            ActiveView::NetworkDiag => "network_diag",
            ActiveView::AdvancedMatrix => "matrix",
            ActiveView::GoalPlanner => "goal_planner",
            ActiveView::GameProfiles => "game_profiles",
            ActiveView::GameOverlay => "game_overlay",
            ActiveView::GameSuitability => "game_suitability",
            ActiveView::GamePrerequisites => "game_prereqs",
            ActiveView::AutomationCenter => "automation",
            ActiveView::CleanAndApps => "clean_apps",
            ActiveView::StartupAndTasks => "startup_tasks",
            ActiveView::WindowsRepair => "windows_repair",
            ActiveView::BackupCenter => "backup",
            ActiveView::GpuTuning => "gpu",
            ActiveView::PrivacyShield => "privacy",
            ActiveView::SupportAbout => "support_about",
            ActiveView::Settings => "settings",
            ActiveView::WindowsSetup => "windows_setup",
            ActiveView::WinTune => "wintune",
        }
    }
}

/// Sub-tabs inside the Clean & Apps view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanAppsSubTab {
    DiskCleaner,
    AppxFeatures,
    WinGetInstaller,
}

/// Sub-tabs inside the Startup, Tasks & Services view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupTasksSubTab {
    StartupApps,
    ScheduledTasks,
    Services,
}

/// Sub-tabs inside the unified Gaming & Performance Hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GamingSubTab {
    #[default]
    LiveMonitor,
    FpsBenchmark,
    GameProfiles,
    GameOverlay,
    GameSuitability,
}

/// Sub-tabs inside the unified Hardware & Sensors Hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HardwareSubTab {
    #[default]
    Specs,
    CpuParking,
    Thermals,
    Disks,
}

/// Sub-tabs inside the unified Drivers & Runtimes Hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DriversSubTab {
    #[default]
    Drivers,
    Prerequisites,
}

/// Sub-tabs inside the unified Repair & Diagnostics Hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepairSubTab {
    #[default]
    WindowsRepair,
    FaultDiagnostics,
}

/// Sorting mode for Advanced Matrix view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatrixSortMode {
    #[default]
    Default,
    NameAsc,
    NameDesc,
    Category,
    Risk,
    Status,
}

/// Sorting mode for Clean & Apps view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CleanSortMode {
    #[default]
    SizeDesc,
    SizeAsc,
    NameAsc,
}

/// Active status filter for Startup & Tasks view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartupStatusFilter {
    #[default]
    All,
    ActiveOnly,
    InactiveOnly,
}

/// Sorting mode for Startup & Tasks view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartupSortMode {
    #[default]
    NameAsc,
    NameDesc,
    StatusActiveFirst,
    StatusInactiveFirst,
    Source,
}

/// Active floating dropdown menu in the top bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveDropdown {
    #[default]
    None,
    Language,
    ThemeStyle,
    ThemeMode,
    ColorScheme,
}

/// Sorting mode for Drivers view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DriverSortMode {
    #[default]
    UpdatesFirst,
    NameAsc,
    Category,
}

/// Sorting mode for Game Prerequisites view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrereqsSortMode {
    #[default]
    MissingFirst,
    NameAsc,
    Category,
}

/// Sorting mode for Privacy Shield view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrivacySortMode {
    #[default]
    UnprotectedFirst,
    NameAsc,
    Category,
}

/// GitHub self-updater status.
#[derive(Debug, Clone, PartialEq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    Available(crate::core::updater::ReleaseInfo),
    UpToDate,
    Downloading { progress_pct: f32 },
    ReadyToRestart { new_binary_path: std::path::PathBuf },
    Failed(String),
}

/// Execution mode determining whether tweak switch clicks apply immediately or stage for batch commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineMode {
    /// Instant execution: toggling a switch immediately applies or reverts the tweak.
    Instant,
    /// Normal execution: toggling a switch stages the change until the user clicks "Apply Selected".
    Normal,
}

/// Staged state transition for a tweak in Normal mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StagedTransition {
    StageApply,
    StageRevert,
}

/// One-click optimization presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetKind {
    Gaming,
    ProAudio,
    LaptopBattery,
}

/// Calculated before and after optimization impact metrics.
#[derive(Debug, Clone)]
pub struct BeforeAfterImpact {
    pub baseline_ram_mb: u64,
    pub current_ram_mb: u64,
    pub ram_saved_mb: i64,
    pub baseline_processes: usize,
    pub current_processes: usize,
    pub processes_saved: i64,
    pub baseline_timer_ns: u64,
    pub current_timer_ns: u64,
    pub baseline_optimized_count: usize,
    pub current_optimized_count: usize,
    pub tweaks_gained: usize,
}

/// Core parking action requested from the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParkingAction {
    UnparkAll,
    RestoreStock,
}

/// Capture the exact current thresholds (fail-closed), record them in the ledger, then change.
/// Never records an invented "previous" value, so Undo always restores what was really there.
pub fn run_parking_action(
    backend: &dyn SystemBackend,
    ledger_path: &std::path::Path,
    action: ParkingAction,
) -> std::result::Result<String, String> {
    let (tweak_id, new_value, ok_msg, err_prefix) = match action {
        ParkingAction::UnparkAll => (
            "cpu_unpark_all",
            "unparked",
            "All CPU cores successfully unparked.",
            "Failed to unpark cores",
        ),
        ParkingAction::RestoreStock => (
            "cpu_parking_stock",
            "parked",
            "Stock core parking thresholds restored.",
            "Failed to restore core parking",
        ),
    };
    let _g = crate::executor::engine::mutation_guard();
    let prev = backend.capture_parking_snapshot().map_err(|e| {
        format!("{err_prefix}: the current settings could not be read, so nothing was changed ({e})")
    })?;
    let ledger = StateLedger::new(ledger_path).ok();
    crate::executor::engine::record_then_change(
        ledger.as_ref(),
        tweak_id,
        "CoreParking:AllLogicalCores",
        &prev.serialize(),
        new_value,
        || match action {
            ParkingAction::UnparkAll => backend.unpark_all_cores(),
            ParkingAction::RestoreStock => backend.restore_stock_parking(),
        },
    )
    .map(|_| ok_msg.to_string())
    .map_err(|e| format!("{err_prefix}: {e}"))
}

/// Write a history-only row (clean-up, AppX batch: nothing to undo). A failure is logged, never
/// dropped silently; it returns whether the row was written.
pub fn record_history_row(
    ledger_path: &std::path::Path,
    write: impl FnOnce(&StateLedger) -> crate::core::error::Result<i64>,
) -> bool {
    match StateLedger::new(ledger_path).and_then(|l| write(&l)) {
        Ok(_) => true,
        Err(e) => {
            tracing::warn!("could not write the change history row: {e}");
            false
        }
    }
}

/// The active power scheme to record as the prior of a plan switch. An unreadable or empty
/// value is an error: recording "" would make the change impossible to undo.
pub fn read_active_scheme_prior(backend: &dyn SystemBackend) -> Result<String, String> {
    match backend.get_active_power_scheme() {
        Ok(g) if !g.trim().is_empty() => Ok(g),
        Ok(_) => Err("the active power plan could not be read, so nothing was changed".to_string()),
        Err(e) => Err(format!(
            "the active power plan could not be read, so nothing was changed ({e})"
        )),
    }
}

/// Result of applying a thermal mode.
#[derive(Debug, Clone, Default)]
pub struct ThermalOutcome {
    pub steps: Vec<crate::modes::thermal_modes::Step>,
    /// Catalog tweaks switched off by this run.
    pub reverted: Vec<String>,
    /// Catalog tweaks switched back on by this run.
    pub reapplied: Vec<String>,
    /// What bringing those tweaks into effect left over.
    pub live: crate::executor::live_effect::LiveOutcome,
}

/// Apply a thermal mode: power/driver/firmware levers (biggest CPU-heat effect first) and, for a
/// manual cooling mode, switch off applied catalog tweaks that add heat (hottest first). Leaving a
/// cooling mode switches those tweaks back on. Every change goes through the change ledger and
/// takes effect at once: tweaks that would need a restart are left as they are and labelled.
pub fn run_thermal_mode(
    backend: &dyn SystemBackend,
    ledger_path: &std::path::Path,
    tweaks: &[TweakDefinition],
    mode: crate::modes::thermal_modes::ThermalMode,
    manual: bool,
    applied: &[String],
    reverted_before: &[String],
) -> ThermalOutcome {
    use crate::modes::thermal_modes::{self as tm, Step, StepStatus, ThermalMode};
    let mut out = ThermalOutcome::default();
    let ledger = match StateLedger::new(ledger_path) {
        Ok(l) => l,
        Err(e) => {
            out.steps.push(Step {
                what: "All".into(),
                status: StepStatus::Failed(format!(
                    "Undo history is unavailable, so nothing was changed ({e})"
                )),
            });
            return out;
        }
    };
    let revert = |ids: &[String], out: &mut ThermalOutcome| {
        for id in ids {
            if let Some(label) = crate::executor::live_effect::label_key(id) {
                let status = StepStatus::NeedsRestart(label);
                out.steps.push(Step { what: format!("tweak:{id}"), status });
                continue;
            }
            let status = match crate::executor::engine::undo_tweak_under_cooling_mode(id, &ledger, backend) {
                Ok(Some(_)) => {
                    out.reverted.push(id.clone());
                    StepStatus::Applied
                }
                Ok(None) => StepStatus::Unsupported("not changed by WinBlast0, left as is".into()),
                Err(e) => StepStatus::Failed(e.to_string()),
            };
            out.steps.push(Step { what: format!("tweak:{id}"), status });
        }
    };
    let reapply = |out: &mut ThermalOutcome| {
        for id in reverted_before {
            let status = match tweaks.iter().find(|t| &t.id == id) {
                Some(t) => match crate::executor::engine::apply_tweak_with(t, &ledger, backend) {
                    Ok(_) => {
                        out.reapplied.push(id.clone());
                        StepStatus::Restored
                    }
                    Err(e) => StepStatus::Failed(e.to_string()),
                },
                None => {
                    // Tweak no longer in the catalog: nothing to switch back on.
                    out.reapplied.push(id.clone());
                    StepStatus::Unsupported("no longer in the catalog".into())
                }
            };
            out.steps.push(Step { what: format!("tweak:{id}"), status });
        }
    };
    let heat = |id: &str| crate::core::tweak_explain::impact(id).heat;
    if !manual {
        out.steps = tm::apply_levers(backend, &ledger, mode, false);
        return out;
    }
    if mode.revert_heat_threshold().is_some() {
        let list = tm::heat_tweaks_to_revert(mode, applied, heat);
        let (big, small): (Vec<String>, Vec<String>) = list.into_iter().partition(|id| heat(id) >= 2);
        // Plan-switching tweaks (heat >= 2) go first so the levers land on the resulting plan.
        revert(&big, &mut out);
        let levers = tm::apply_levers(backend, &ledger, mode, true);
        out.steps.extend(levers);
        revert(&small, &mut out);
    } else if mode == ThermalMode::Default {
        out.steps = tm::apply_levers(backend, &ledger, mode, true);
        reapply(&mut out);
    } else {
        reapply(&mut out);
        let levers = tm::apply_levers(backend, &ledger, mode, true);
        out.steps.extend(levers);
    }
    let changed: Vec<&TweakDefinition> =
        tweaks.iter().filter(|t| out.reverted.contains(&t.id) || out.reapplied.contains(&t.id)).collect();
    if !changed.is_empty() {
        out.live = crate::executor::live_effect::refresh(&changed, backend);
    }
    out
}

/// Post-rollback platform snapshot gathered off the UI thread.
#[derive(Debug, Clone)]
pub struct RollbackRefreshData {
    pub gpus: Vec<DetectedGpu>,
    pub hags_enabled: bool,
    pub mpo_disabled: bool,
    pub core_parking: CoreParkingState,
    pub power_schemes: Vec<PowerSchemeInfo>,
    pub hibernation_status: HibernationStatus,
    pub needs_tweak_rescan: bool,
    pub needs_telemetry_audit: bool,
    pub needs_startup_refresh: bool,
    pub needs_features_refresh: bool,
}

/// Power action category for scoped concurrency guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerActionKind {
    Scheme,
    Hibernation,
    UsbPower,
}

/// Typed background worker messages communicated back to the UI thread.
#[derive(Debug)]
pub enum WorkerEvent {
    /// Windows settings were read (and something was changed, if `outcome` is set).
    WinTune {
        /// Which worker sent it (`WinTuneState::accept_data`).
        generation: u64,
        data: Option<Box<wintune::WinTuneData>>,
        outcome: Option<wintune::WinTuneOutcome>,
    },
    ScanCompleted {
        epoch: u64,
        results: Vec<ScanResult>,
    },
    ScanFailed {
        epoch: u64,
        error: String,
    },
    SingleTweakUpdated {
        epoch: u64,
        tweak_id: String,
        result: ScanResult,
    },
    SingleTweakFailed {
        epoch: u64,
        tweak_id: String,
        error: String,
    },
    ApplyCompleted(Result<usize, String>),
    /// Per-tweak outcome of the last batch (sent before `ApplyCompleted`).
    BatchReported(Box<crate::executor::engine::BatchReport>),
    /// "Prove it": a measurement finished (`after` = it is the "after" one).
    ProveMeasured { after: bool, set: crate::tools::prove::ProveSet },
    /// The measurement worker stopped with an error.
    ProveFailed(String),
    /// Preview: the value now of each pending action (index-aligned with `pending_items`).
    PreviewNow { gen: u64, texts: Vec<String> },
    /// "Off" found no recorded earlier value for these tweaks and left them as they are.
    OffUnrecorded(Vec<String>),
    /// Settings Guard: the tweaks the undo history says are in effect (read after each scan).
    GuardActive(std::collections::BTreeSet<String>),
    RestorePointsLoaded(Vec<RestorePoint>),
    RestorePointCreated(Result<(), String>),
    RollbackCompleted(Result<RollbackRefreshData, String>),
    GpuMsiUpdated {
        pnp_id: String,
        result: Result<(), String>,
        gpus: Option<Vec<DetectedGpu>>,
    },
    LatencyUpdated(LatencySnapshot),
    TelemetryAuditCompleted(TelemetryAuditResult),
    MetricsSnapshot(SystemMetrics),
    LatencyBenchmarkCompleted(LatencyBenchmarkSnapshot),
    LatencyBenchmarkFailed(String),
    CoreParkingUpdated(CoreParkingState),
    /// A thermal mode finished applying.
    ThermalModeApplied {
        mode: crate::modes::thermal_modes::ThermalMode,
        manual: bool,
        outcome: ThermalOutcome,
    },
    /// Readings for the automatic thermal mode: CPU load, raw CPU temperature, graphics load.
    ThermalAutoSample { cpu: f32, temp: Option<f32>, gpu: Option<f32>, clocks: Box<crate::hardware::clocks::Clocks> },
    /// A refresh worker died; clears the in-flight flag so parking buttons never stay locked.
    CoreParkingRefreshFailed(String),
    CoreParkingActionCompleted {
        state: Option<CoreParkingState>,
        msg: Result<String, String>,
    },
    HagsUpdated {
        enable: bool,
        result: Result<(), String>,
    },
    MpoUpdated {
        disable: bool,
        result: Result<(), String>,
    },
    TelemetryHostsBlocked(Result<usize, String>),
    TelemetryServicesNeutralized(Result<usize, String>),
    CleanTargetsScanned(Vec<CleanTargetScan>),
    CleanScanFailed(String),
    CleanExecuted(Result<CleanExecutionReport, String>),
    AppxAndFeaturesLoaded {
        appx: Vec<InstalledAppxPackage>,
        features: Vec<WindowsOptionalFeature>,
        kfm_warn: Option<String>,
    },
    AppxScanFailed(String),
    AppxBatchRemoved(Result<usize, String>),
    FeatureToggled {
        name: String,
        result: Result<FeatureInstallState, String>,
    },
    OneDriveEdgeResult(Result<String, String>),
    WinGetInstallResult(Result<String, String>),
    StartupAndTasksLoaded {
        startup: Vec<StartupEntry>,
        tasks: Vec<LiveScheduledTaskInfo>,
        services: Vec<LiveServiceInfo>,
    },
    StartupScanFailed(String),
    StartupEntryToggled(Result<String, String>),
    ScheduledTaskRunResult(Result<String, String>),
    ServiceLiveUpdated(Result<String, String>),
    PlatformInventoryLoaded {
        dimms: Vec<RamDimmInfo>,
        volumes: Vec<StorageVolumeInfo>,
        sec: PlatformSecurityInfo,
        schemes: Vec<PowerSchemeInfo>,
        hib: HibernationStatus,
    },
    PowerActionCompleted {
        kind: PowerActionKind,
        schemes: Vec<PowerSchemeInfo>,
        hib: HibernationStatus,
        msg: Result<String, String>,
    },
    ExplorerRestarted(Result<String, String>),
    /// The running system was refreshed after tweaks were applied or undone.
    LiveRefreshed {
        ids: Vec<String>,
        outcome: crate::executor::live_effect::LiveOutcome,
        skipped: usize,
    },
    BaselineReset(Result<(Option<SystemBaseline>, Option<SystemBaseline>), String>),
    StatusUpdate(String),
    PerfBenchmarkCompleted(crate::tools::performance_tests::BenchmarkScore),
    UpdateCheckCompleted(Result<Option<crate::core::updater::ReleaseInfo>, String>),
    UpdateDownloadCompleted(Result<std::path::PathBuf, String>),
    ThermalSnapshot(crate::hardware::thermal::SystemThermalSnapshot),
    /// Lever capabilities of this PC and the PawnIO offer (checked once after start).
    ThermalCaps(
        Vec<(crate::modes::thermal_modes::Lever, crate::modes::thermal_modes::Capability)>,
        crate::hardware::pawnio_setup::Offer,
    ),
    CalibrateProgress(usize, usize),
    CalibrateDone(Result<crate::modes::thermal_modes::FreqCalibration, String>),
    PawnioDone(Result<(), String>),
    /// PawnIO removed (setting "PawnIO driver" switched off).
    PawnioRemoved(Result<(), String>),
    /// The live-telemetry thread stopped (panic); the message says why (D2).
    MonitorStopped(String),
    /// CPU topology detected after startup (D7).
    CpuDetected(CpuInfo),
    /// Newest ledger rows and the number of active (not rolled back) changes (D3).
    LedgerLoaded(Result<(Vec<LedgerEntry>, usize), String>),
    BiosInfoLoaded(crate::hardware::bios::BiosSystemInfo),
    DiskReportLoaded(crate::hardware::disks::DiskSubsystemReport),
    /// Result of an asynchronous ReTrim of all fixed volumes.
    DiskTrimCompleted(std::result::Result<String, String>),
    /// Game profiles reloaded (after a scan or apply/revert).
    GameProfilesLoaded { profiles: Vec<crate::tools::game_profiles::GameProfile>, message: Option<String> },
    /// Overlay settings read or changed.
    GameOverlayLoaded { settings: crate::tools::game_overlay::GameOverlaySettings, error: Option<String> },
    /// Prerequisite scan finished.
    PrereqsScanned(Vec<crate::tools::game_prereqs::GamePrerequisiteItem>),
    /// One prerequisite install finished (finished = last of a batch).
    PrereqInstalled { item: Option<Box<crate::tools::game_prereqs::GamePrerequisiteItem>>, message: String, next: Option<String> },
    /// Network probe finished.
    NetworkProbed(crate::tools::network_diag::NetworkDiagnostics),
    /// DNS action finished (real result, not an assumed success).
    NetworkActionDone(std::result::Result<String, String>),
    /// DNS settings read or changed.
    Dns(Box<dns::DnsReport>),
    /// A named profile switch finished (`app::profiles`).
    ProfileSwitched(Box<profiles::SwitchDone>),
    /// Running-game detection finished.
    GameTelemetryProbed(crate::tools::gaming_stats::LiveGameTelemetry),
    /// One repair routine finished (log line + whether the run is complete).
    RepairStepDone { id: String, result: std::result::Result<String, String>, finished: bool },
    /// Fault diagnostics scan finished.
    FaultReportLoaded(crate::tools::diagnostics::FaultDiagnosticsReport),
    /// A fault remediation finished (a rescan follows automatically).
    FaultActionDone(std::result::Result<String, String>),
    /// System health assessment finished.
    HealthAssessed(crate::tools::automation::SystemHealthAssessment),
    HealthAssessFailed(String),
    /// Memory / working-set trim finished.
    /// A RAM clean finished (manual or "clean this program").
    RamCleaned(crate::core::ram::CleanReport),
    /// Program list for the RAM cleaner, the window in front, and the lists now.
    RamProcessesLoaded {
        procs: std::result::Result<Vec<crate::core::ram::ProcessMemory>, String>,
        foreground: Option<u32>,
        snapshot: crate::core::ram::MemorySnapshot,
    },
    RamFactsLoaded(crate::core::ram::RamFacts),
    /// One reading of the automatic mode, with the clean it made (if any).
    RamAutoChecked {
        decision: crate::core::ram::AutoDecision,
        report: Option<crate::core::ram::CleanReport>,
        snapshot: crate::core::ram::MemorySnapshot,
    },
    /// The old daily memory task: removed through the undo history (`Ok(true)`), or not there.
    RamOldTaskRemoved(std::result::Result<bool, String>),
    /// Scheduled maintenance task statuses (after a refresh or toggle).
    MaintenanceTasksLoaded { tasks: Vec<crate::tools::automation::MaintenanceTaskStatus>, error: Option<String> },
    /// A driver install / backup finished; carries the updated item and a status line.
    DriverItemUpdated { item: crate::hardware::driver_update::DriverUpdateItem, message: String },
    DriverScanCompleted(Vec<crate::hardware::driver_update::DriverUpdateItem>),
    AutoTuneCompleted(Result<crate::tools::automation::AutoTuneResult, String>),
    StartupBatchToggled(Result<(usize, bool), String>),
    TasksBatchToggled(Result<(usize, bool), String>),
}

struct WorkerDropGuard<P: FnOnce(String) -> WorkerEvent> {
    tx: crossbeam_channel::Sender<WorkerEvent>,
    waker: Option<Waker>,
    completed: bool,
    panic_msg: Option<String>,
    on_panic_event: Option<P>,
}

impl<P: FnOnce(String) -> WorkerEvent> Drop for WorkerDropGuard<P> {
    fn drop(&mut self) {
        if !self.completed {
            if let Some(mk_event) = self.on_panic_event.take() {
                let msg = self
                    .panic_msg
                    .take()
                    .unwrap_or_else(|| "Worker thread panicked unexpectedly".to_string());
                let _ = self.tx.send(mk_event(msg));
            }
        }
        if let Some(ref w) = self.waker {
            w();
        }
    }
}

fn panic_payload_to_string(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "Unknown worker panic".to_string()
    }
}

/// Run `work` until it returns, starting it again after a crash: one bad reading must not end
/// Automatic in a program that runs for days. After the fourth crash without ten good minutes in
/// between it gives up and returns the message.
fn run_restarting(pause: std::time::Duration, mut work: impl FnMut()) -> Option<String> {
    let mut crashes = 0u32;
    loop {
        let started = std::time::Instant::now();
        let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut work)).err()?;
        let msg = panic_payload_to_string(payload);
        crashes = if started.elapsed().as_secs() >= 600 { 1 } else { crashes + 1 };
        if crashes > 3 {
            return Some(msg);
        }
        tracing::warn!("monitor crashed ({msg}), starting it again");
        std::thread::sleep(pause * crashes);
    }
}

/// Spawn a panic-safe background worker thread with RAII `Drop` notification so
/// in-flight flags can NEVER become permanently stuck on unexpected panics.
/// Window text for a request through the agent that did not happen.
fn agent_error_text(e: &crate::agent::client::AgentError, lang: Language) -> String {
    use crate::agent::client::AgentError as E;
    use crate::agent::protocol::ErrorCode;
    let t = |key: &str, args: &[&str]| crate::core::extra_i18n::trf(lang, key, args);
    match e {
        E::UacCancelled => t("AgentErrUac", &[]),
        E::NotRunning => t("AgentErrStart", &[""]),
        E::StartFailed(why) => t("AgentErrStart", &[why]),
        E::NotTheAgent(_) => t("AgentErrNotAgent", &[]),
        E::Refused(ErrorCode::VersionMismatch, _) => t("AgentErrVersion", &[]),
        // The agent already wrote engine errors in the window's language.
        E::Refused(ErrorCode::Engine, why) => why.clone(),
        E::Refused(ErrorCode::ExpertTweak, ids) => t("AgentErrExpert", &[&agent_titles(ids, lang)]),
        E::Refused(ErrorCode::OtherProfile, ids) => t("AgentErrOtherProfile", &[&agent_titles(ids, lang)]),
        E::Refused(ErrorCode::NotAdministrator, _) => t("AgentErrNotAdmin", &[]),
        E::Refused(_, why) => t("AgentErrRefused", &[why]),
        E::NotInstalled(path) => {
            let path = crate::core::install::installed_exe().map_or_else(|| path.clone(), |p| p.display().to_string());
            t("AgentErrNotInstalled", &[&path])
        }
        E::Io(why) => t("AgentErrIo", &[why]),
        E::Unexpected => t("AgentErrIo", &[&e.to_string()]),
    }
}

/// Tweak titles in the window's language for a list of ids (`a, b` as the agent sends them).
fn agent_titles(ids: &str, lang: Language) -> String {
    let ids: Vec<String> = ids.split(", ").map(str::to_string).collect();
    titles_of(&ids, lang)
}

fn titles_of(ids: &[String], lang: Language) -> String {
    ids.iter()
        .map(|id| match crate::core::tweak_i18n::localize_tweak(lang, id) {
            Some(t) => t.title.to_string(),
            None => crate::core::risk::embedded_title(id).unwrap_or(id).to_string(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The window text for ids that cannot be changed without administrator rights in the window,
/// or `None` when the route can go ahead.
fn agent_blocked_text(routes: &[&crate::agent::route::Route], lang: Language) -> Option<String> {
    let expert: Vec<String> = routes.iter().flat_map(|r| r.expert.iter().cloned()).collect();
    let other: Vec<String> = routes.iter().flat_map(|r| r.other_profile.iter().cloned()).collect();
    let t = |key: &str, ids: &[String]| crate::core::extra_i18n::trf(lang, key, &[&titles_of(ids, lang)]);
    match (expert.is_empty(), other.is_empty()) {
        (true, true) => None,
        (false, true) => Some(t("AgentErrExpert", &expert)),
        (true, false) => Some(t("AgentErrOtherProfile", &other)),
        (false, false) => Some(format!("{}\n{}", t("AgentErrExpert", &expert), t("AgentErrOtherProfile", &other))),
    }
}

/// The per-user undo history the window writes itself (agent under another account).
fn open_user_ledger(lang: Language) -> Result<StateLedger, String> {
    let path = crate::core::data_dir::user_ledger_path().ok_or_else(|| crate::core::extra_i18n::trf(lang, "AgentErrIo", &["%LOCALAPPDATA%"]))?;
    StateLedger::new(&path).map_err(|e| crate::core::wintune_i18n::error_text(&e, lang))
}

/// 2.0 two processes: Off and apply while the window has no administrator rights. Machine work
/// goes to the agent; when the agent runs under another account, per-user tweaks are made here
/// in the per-user ledger (`agent::route`). Nothing at all is changed when some ids cannot be made
/// in this mode (Expert tweaks, mixed tweaks under another account): the text says which.
/// Returns the rows undone, the ids without a recorded value, and the apply report.
fn apply_via_agent(
    to_apply: &[String],
    to_revert: &[String],
    tweaks: &[crate::core::risk::TweakDefinition],
    backend: &dyn SystemBackend,
    lang: Language,
) -> Result<(usize, Vec<String>, Option<crate::executor::engine::BatchReport>), String> {
    use crate::agent::{client::with_agent, route::route};
    let same_profile = with_agent(lang, |c| Ok(c.same_profile)).map_err(|e| agent_error_text(&e, lang))?;
    let (on, off) = (route(to_apply, tweaks, same_profile), route(to_revert, tweaks, same_profile));
    if let Some(text) = agent_blocked_text(&[&on, &off], lang) {
        return Err(text);
    }
    let (mut count, mut unrecorded, mut report) = (0usize, Vec::new(), None);
    if !on.agent.is_empty() || !off.agent.is_empty() {
        with_agent(lang, |c| {
            if !off.agent.is_empty() {
                let (n, missing) = c.undo_tweaks(&off.agent)?;
                count += n;
                unrecorded.extend(missing);
            }
            if !on.agent.is_empty() {
                report = Some(c.apply(&on.agent)?);
            }
            Ok(())
        })
        .map_err(|e| agent_error_text(&e, lang))?;
    }
    if !on.window.is_empty() || !off.window.is_empty() {
        let ledger = open_user_ledger(lang)?;
        if !off.window.is_empty() {
            let (n, missing) = crate::executor::engine::undo_tweaks_by_id_with(&off.window, &ledger, backend)
                .map_err(|e| crate::core::wintune_i18n::error_text(&e, lang))?;
            count += n;
            unrecorded.extend(missing);
        }
        if !on.window.is_empty() {
            let mine = crate::executor::engine::apply_batch_with(&on.window, tweaks, &ledger, backend);
            report = Some(match report.take() {
                Some(mut r) => {
                    r.results.extend(mine.results);
                    r
                }
                None => mine,
            });
        }
    }
    Ok((count, unrecorded, report))
}

/// "Windows default" while the window has no administrator rights (see [`apply_via_agent`]).
fn reset_via_agent(
    ids: &[String],
    tweaks: &[crate::core::risk::TweakDefinition],
    backend: &dyn SystemBackend,
    lang: Language,
) -> Result<usize, String> {
    use crate::agent::{client::with_agent, route::route};
    let same_profile = with_agent(lang, |c| Ok(c.same_profile)).map_err(|e| agent_error_text(&e, lang))?;
    let r = route(ids, tweaks, same_profile);
    if let Some(text) = agent_blocked_text(&[&r], lang) {
        return Err(text);
    }
    let mut count = 0;
    if !r.agent.is_empty() {
        count += with_agent(lang, |c| c.reset_to_default(&r.agent)).map_err(|e| agent_error_text(&e, lang))?;
    }
    if !r.window.is_empty() {
        let ledger = open_user_ledger(lang)?;
        count += crate::executor::engine::reset_to_windows_default_with(&r.window, tweaks, &ledger, backend)
            .map_err(|e| crate::core::wintune_i18n::error_text(&e, lang))?;
    }
    Ok(count)
}

fn spawn_guarded_worker<F, P>(
    tx: crossbeam_channel::Sender<WorkerEvent>,
    waker: Option<Waker>,
    on_panic_event: P,
    body: F,
) where
    F: FnOnce(&crossbeam_channel::Sender<WorkerEvent>) + Send + 'static,
    P: FnOnce(String) -> WorkerEvent + Send + 'static,
{
    std::thread::spawn(move || {
        let mut guard = WorkerDropGuard {
            tx,
            waker,
            completed: false,
            panic_msg: None,
            on_panic_event: Some(on_panic_event),
        };
        let tx_ref = guard.tx.clone();
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            body(&tx_ref);
        })) {
            Ok(()) => {
                guard.completed = true;
            }
            Err(payload) => {
                guard.panic_msg = Some(panic_payload_to_string(payload));
            }
        }
    });
}

/// Top-level application state.
pub struct AppState {
    pub backend: Arc<dyn SystemBackend>,
    pub is_elevated: bool,
    pub mode: AppMode,
    pub engine_mode: EngineMode,
    pub active_view: ActiveView,
    pub clean_sub_tab: CleanAppsSubTab,
    pub startup_sub_tab: StartupTasksSubTab,
    pub sidebar_open: bool,
    pub language: Language,
    pub theme_mode: ThemeMode,
    pub color_scheme: ColorScheme,
    /// Signature look; `None` = classic scheme x style x mode.
    pub signature_theme: Option<crate::core::theme::SignatureTheme>,
    pub theme_palette: ThemePalette,
    pub core_parking: CoreParkingState,
    pub latest_latency_bench: Option<LatencyBenchmarkSnapshot>,
    pub latency_before: Option<LatencyBenchmarkSnapshot>,
    pub latency_after: Option<LatencyBenchmarkSnapshot>,
    pub is_benchmarking_latency: bool,
    pub tweaks: Arc<Vec<TweakDefinition>>,
    pub scan_results: Vec<ScanResult>,
    pub scan_index: HashMap<String, usize>,
    pub selected_tweaks: HashSet<String>,
    pub staged_transitions: HashMap<String, StagedTransition>,
    pub in_flight_tweaks: HashSet<String>,
    /// Changed, but a part only takes effect after a restart.
    pub restart_pending: HashSet<String>,
    live_note: Option<String>,
    explorer_turn: Arc<std::sync::atomic::AtomicU64>,
    pub pending_actions: Vec<TweakAction>,
    /// Pending mutations paired with direction flag (`true` = revert to default, `false` = apply optimization).
    pub pending_items: Vec<(TweakAction, bool)>,
    pub inspected_tweak: Option<(String, Vec<TweakAction>)>,
    pub search_query: String,
    pub search_edit: TextEdit,
    last_synced_search: String,
    pub selected_category: Option<String>,
    pub show_diff_preview: bool,
    /// Preview (2.0): what Windows has now for each of `pending_items`, read on a worker when the
    /// preview opens. Empty while it is being read.
    pub preview_now: Vec<String>,
    preview_gen: u64,
    pub os_info: Option<WindowsInfo>,
    pub cpu_info: Option<CpuInfo>,
    pub gpus: Vec<DetectedGpu>,
    pub latency: Option<LatencySnapshot>,
    pub hags_enabled: bool,
    pub mpo_disabled: bool,
    pub telemetry_audit: Option<TelemetryAuditResult>,
    pub restore_points: Vec<RestorePoint>,
    pub ledger_history: Vec<LedgerEntry>,
    pub ledger_path: PathBuf,
    /// Shown at startup when the ledger could not be opened or had interrupted changes (A7).
    pub ledger_notice: Option<String>,
    /// Why there is no undo history (kept for the diagnostics file).
    pub ledger_error: Option<String>,
    /// Older undo histories that are not used; said once, in the user's language.
    pub unused_history: Vec<std::path::PathBuf>,
    /// Active (not rolled back) changes in the whole ledger; `ledger_history` holds one page.
    pub ledger_active_count: usize,
    pub ledger_refresh_inflight: bool,
    pub ledger_refresh_again: bool,
    pub profile_path: PathBuf,
    pub active_goal: crate::graph::astar::OptimizationGoal,
    pub planned_path: Option<crate::graph::astar::OptimizationPlan>,
    pub raven_resolutions: Vec<crate::graph::raven::ConflictResolution>,
    pub scheduled_order: Option<crate::graph::dijkstra::ExecutionOrder>,
    pub is_scanning: bool,
    scan_worker_inflight: bool,
    mutated_during_scan: HashSet<String>,
    pub is_applying: bool,
    pub is_rolling_back: bool,
    pub hags_inflight: bool,
    pub mpo_inflight: bool,
    pub gpu_msi_inflight: HashSet<String>,
    pub core_parking_inflight: bool,
    /// An unpark/restore worker is running (refreshes alone do not lock the buttons).
    pub core_parking_action_inflight: bool,
    /// Current thermal & fan mode.
    pub thermal_mode: crate::modes::thermal_modes::ThermalMode,
    pub thermal_auto: bool,
    pub thermal_auto_ceiling: crate::modes::thermal_modes::ThermalMode,
    pub thermal_busy: bool,
    pub thermal_steps: Vec<crate::modes::thermal_modes::Step>,
    pub thermal_reverted_tweaks: Vec<String>,
    pub thermal_governor: crate::modes::thermal_modes::AutoGovernor,
    pub thermal_auto_input: Option<crate::modes::thermal_modes::AutoInput>,
    /// Clocks Automatic saw last and what it made of them (for the Thermal page).
    /// What the last "Apply" batch did to each tweak (applied and read back, unchanged, failed).
    pub last_batch_report: Option<crate::executor::engine::BatchReport>,
    /// The report of the last batch is open (shown after a batch of two or more tweaks, or one
    /// that failed).
    pub show_batch_report: bool,
    /// "Prove it": the "before" measurement (saved next to the undo history, so it survives the
    /// restarts that start-up time needs), the "after" one, and whether one is running.
    pub prove_before: Option<crate::tools::prove::ProveSet>,
    pub prove_after: Option<crate::tools::prove::ProveSet>,
    pub prove_running: bool,
    /// How many readings a measurement takes (tests use fewer).
    pub prove_plan: crate::tools::prove::Plan,
    /// Laptop or desktop for the preset engine; `None` = measured (`HwProfile`). Tests set it.
    pub laptop_override: Option<bool>,
    /// Settings Guard: applied tweaks whose values are no longer in place (Windows or another
    /// program set them back). Found after each scan; never changed without a click.
    pub guard_resets: Vec<String>,
    /// Tweaks the user chose to leave as Windows set them (saved in the settings). A tweak leaves
    /// this list when it is applied again.
    pub guard_ignored: std::collections::BTreeSet<String>,
    pub thermal_auto_clocks: Option<(crate::hardware::clocks::Clocks, crate::modes::thermal_modes::ClockVerdict)>,
    thermal_clock_watch: crate::modes::thermal_modes::ClockWatch,
    /// Holds the CPU in a cooler mode while it is too hot (every manual mode).
    pub thermal_guard: crate::modes::thermal_modes::HeatGuard,
    /// Last CPU temperature the guard saw (for the Thermal page).
    pub thermal_guard_temp: Option<f32>,
    pub thermal_last_switch: std::time::Instant,
    pub thermal_last_eval: std::time::Instant,
    /// Mode clicked while another change was running; applied as soon as that is done.
    pub thermal_pending: Option<crate::modes::thermal_modes::ThermalMode>,
    /// What each lever can do on this PC (checked once after start).
    pub thermal_caps: Vec<(crate::modes::thermal_modes::Lever, crate::modes::thermal_modes::Capability)>,
    /// Calibrate is running / its last result text key and arguments.
    pub calibrating: bool,
    pub calibrate_progress: Option<(usize, usize)>,
    pub calibrate_result: Option<Result<crate::modes::thermal_modes::FreqCalibration, String>>,
    calibrate_cancel: Arc<std::sync::atomic::AtomicBool>,
    /// PawnIO card: what to offer, whether the setup runs, its last result, and "Not now".
    pub pawnio_offer: crate::hardware::pawnio_setup::Offer,
    pub pawnio_busy: bool,
    pub pawnio_result: Option<Result<(), String>>,
    pub pawnio_dismissed: bool,
    /// Setting "PawnIO driver": install it by itself when missing (on by default).
    pub pawnio_auto: bool,
    /// Setting "Expert tweaks": list tweaks that weaken a Windows protection (off by default).
    pub show_expert: bool,
    /// Settings switch: changes go through the elevated agent when the window is not elevated.
    pub agent_window: bool,
    /// The automatic install was tried in this run (once per run).
    pub pawnio_auto_tried: bool,
    /// The running PawnIO job was started by WinBlast0, not by a click.
    pub pawnio_job_auto: bool,
    /// The window is hidden in the tray or minimized: only what Automatic needs keeps running.
    pub background: bool,
    background_flag: Arc<std::sync::atomic::AtomicBool>,
    thermal_auto_flag: Arc<std::sync::atomic::AtomicBool>,
    /// Wakes the monitor thread before its next turn.
    monitor_kick: crossbeam_channel::Sender<()>,
    monitor_kicked: Option<crossbeam_channel::Receiver<()>>,
    /// Re-apply the persisted thermal mode's levers once after launch.
    pub thermal_reapply_pending: bool,
    /// The running undo is one of a thermal mode's changes.
    rollback_of_thermal: bool,
    /// Parking action clicked while a refresh was running; started when it finishes.
    pub pending_parking_action: Option<ParkingAction>,
    pub power_scheme_inflight: bool,
    pub hibernation_inflight: bool,
    pub usb_power_inflight: bool,
    pub telemetry_hosts_inflight: bool,
    pub telemetry_services_inflight: bool,
    pub restore_point_inflight: bool,
    pub baseline_reset_inflight: bool,
    pub pending_post_baseline: bool,
    pub status_spec: StatusMessageSpec,
    pub status_message: String,
    pub current_epoch: u64,
    pub show_changelog: bool,
    pub hidden_tweaks: HashSet<String>,
    pub progress: f32,
    pub progress_message: Option<String>,

    // v0.7.0 Clean & Apps State
    pub clean_targets: Vec<CleanTargetScan>,
    pub last_clean_report: Option<CleanExecutionReport>,
    pub installed_appx: Vec<InstalledAppxPackage>,
    pub selected_appx: HashSet<String>,
    pub appx_filter_edit: TextEdit,
    pub winget_filter_edit: TextEdit,
    pub optional_features: Vec<WindowsOptionalFeature>,
    pub selected_winget: HashSet<String>,
    pub onedrive_kfm_warning: Option<String>,
    pub clean_apps_busy: bool,
    clean_apps_inflight: usize,
    clean_scan_inflight: bool,
    appx_scan_inflight: bool,
    clean_apps_mutating: bool,

    // v0.7.0 Startup, Tasks & Services State
    pub startup_entries: Vec<StartupEntry>,
    pub selected_startup_entries: HashSet<String>,
    pub scheduled_tasks: Vec<LiveScheduledTaskInfo>,
    pub selected_scheduled_tasks: HashSet<String>,
    pub live_services: Vec<LiveServiceInfo>,
    pub hide_microsoft_tasks: bool,
    pub startup_filter_edit: TextEdit,
    pub startup_tasks_busy: bool,
    startup_tasks_inflight: usize,
    startup_scan_inflight: bool,
    startup_mutating: bool,

    // v0.7.0 Platform Hardware, Power & Autounattend State
    pub ram_dimms: Vec<RamDimmInfo>,
    pub storage_volumes: Vec<StorageVolumeInfo>,
    pub platform_security: Option<PlatformSecurityInfo>,
    pub power_schemes: Vec<PowerSchemeInfo>,
    pub hibernation_status: HibernationStatus,
    /// Windows settings page.
    pub wintune: wintune::WinTuneState,
    pub unattend_opts: UnattendOptions,
    pub unattend_last_export: Option<String>,

    // Real-time Task Manager style monitoring (v1.4.0 adaptive interval)
    pub realtime_metrics: Option<SystemMetrics>,
    pub cpu_sparkline: Vec<f32>,
    pub ram_sparkline: Vec<f32>,
    pub initial_baseline: Option<SystemBaseline>,
    pub latest_baseline: Option<SystemBaseline>,
    pub telemetry_interval_ms: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub window_icon_attached: bool,

    // Latency & GPU power optimization (Milestone 2 dirty-rect throttling)
    pub last_interaction_secs: f64,
    pub last_render_secs: f64,
    pub last_cpu_metric: f32,
    pub last_ram_metric: f32,

    // Background worker communication channel
    pub rx_events: crossbeam_channel::Receiver<WorkerEvent>,
    pub tx_events: crossbeam_channel::Sender<WorkerEvent>,
    pub waker: Option<Waker>,

    // v1.1.0 Advanced Themes & Diagnostics Subsystems
    pub theme_style: crate::core::theme::UiThemeStyle,
    pub bios_info: Option<crate::hardware::bios::BiosSystemInfo>,
    pub is_bios_scanning: bool,
    pub fault_report: Option<crate::tools::diagnostics::FaultDiagnosticsReport>,
    pub fault_scanning: bool,
    pub fault_action_inflight: bool,
    pub thermal_snapshot: Option<crate::hardware::thermal::SystemThermalSnapshot>,
    /// Set while the Thermal page is open; the monitor thread reads thermals only then (D4).
    pub thermal_view_open: Arc<std::sync::atomic::AtomicBool>,
    /// Why live telemetry stopped, if it did (D2).
    pub monitor_error: Option<String>,
    pub is_thermal_scanning: bool,
    pub disk_report: Option<crate::hardware::disks::DiskSubsystemReport>,
    pub is_disk_scanning: bool,
    /// `current_time_secs` when the last disk report arrived (drives the 60 s SMART refresh).
    pub disk_report_at_secs: f64,
    pub disk_trim_inflight: bool,
    pub perf_score: Option<crate::tools::performance_tests::BenchmarkScore>,
    pub is_benchmarking_perf: bool,
    pub game_telemetry: crate::tools::gaming_stats::LiveGameTelemetry,
    pub network_diag: Option<crate::tools::network_diag::NetworkDiagnostics>,
    pub network_probe_inflight: bool,
    pub network_action_inflight: bool,
    pub dns: dns::DnsPage,
    /// Named profiles (Automation page and the tray).
    pub profiles: profiles::ProfilesPage,
    pub game_probe_inflight: bool,
    pub game_profiles: Vec<crate::tools::game_profiles::GameProfile>,
    pub game_overlay: crate::tools::game_overlay::GameOverlaySettings,
    pub game_profile_inflight: Option<String>,
    pub overlay_inflight: bool,
    pub repair_tasks: Vec<crate::tools::windows_repair::RepairTask>,
    pub repair_log: Vec<String>,
    /// Repair task currently running on the worker ("all" while running the whole suite).
    pub repair_running: Option<String>,
    pub driver_updates: Vec<crate::hardware::driver_update::DriverUpdateItem>,
    pub is_driver_scanning: bool,
    pub driver_install_in_flight: Option<String>,

    // v1.4.0 Diagnostics, Game Prerequisites & Automation Subsystems
    pub driver_search_edit: TextEdit,
    pub driver_category_filter: Option<crate::hardware::driver_update::DriverCategory>,
    pub game_prereqs: Vec<crate::tools::game_prereqs::GamePrerequisiteItem>,
    pub is_prereqs_scanning: bool,
    pub prereq_install_in_flight: Option<String>,
    pub prereq_filter_edit: TextEdit,
    pub auto_tune_plan: Option<crate::tools::automation::AutoTunePlan>,
    pub auto_tune_result: Option<crate::tools::automation::AutoTuneResult>,
    pub selected_auto_tune_profile: crate::tools::automation::AutoTuneProfile,
    pub system_health: Option<crate::tools::automation::SystemHealthAssessment>,
    pub system_health_assessment: Option<crate::tools::automation::SystemHealthAssessment>,
    pub maintenance_tasks: Vec<crate::tools::automation::MaintenanceTaskStatus>,
    /// RAM cleaner: settings (saved with the user settings), last result, program list.
    pub ram_settings: crate::core::ram::RamSettings,
    pub last_ram_report: Option<crate::core::ram::CleanReport>,
    pub ram_processes: Option<std::result::Result<Vec<crate::core::ram::ProcessMemory>, String>>,
    pub ram_foreground: Option<u32>,
    pub ram_snapshot: Option<crate::core::ram::MemorySnapshot>,
    pub ram_procs_loading: bool,
    pub ram_facts: Option<crate::core::ram::RamFacts>,
    pub ram_facts_loading: bool,
    /// Last decision of the automatic mode (shown under its switch).
    pub ram_auto_state: Option<crate::core::ram::AutoDecision>,
    ram_auto_inflight: bool,
    /// Monotonic clock of the automatic mode: when it last read memory and last cleaned.
    ram_clock: std::time::Instant,
    ram_auto_checked_secs: Option<u64>,
    ram_auto_cleaned_secs: Option<u64>,
    pub is_running_automation: bool,
    pub is_assessing_health: bool,
    pub maintenance_inflight: bool,

    // v1.5.0 Self-Updater, Unified Hubs, and Sorting
    pub update_status: UpdateStatus,
    pub matrix_sort_mode: MatrixSortMode,
    pub clean_sort_mode: CleanSortMode,
    pub startup_sort_mode: StartupSortMode,
    pub startup_status_filter: StartupStatusFilter,
    pub active_dropdown: ActiveDropdown,
    pub driver_sort_mode: DriverSortMode,
    pub prereqs_sort_mode: PrereqsSortMode,
    pub privacy_sort_mode: PrivacySortMode,
    pub gaming_sub_tab: GamingSubTab,
    pub hardware_sub_tab: HardwareSubTab,
    pub drivers_sub_tab: DriversSubTab,
    pub repair_sub_tab: RepairSubTab,
    pub current_time_secs: f64,
    /// Busy-operation bitmask (see `busy_mask`) captured when the user dismissed the HUD.
    /// The HUD stays hidden only while no *other* operation starts; it is cleared once idle.
    pub hud_dismissed_mask: u32,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    /// Initialize state against the live Windows OS.
    pub fn new() -> Self {
        Self::new_with_backend(Arc::new(RealBackend))
    }

    /// Initialize state using an explicit backend (`RealBackend` or `SandboxEnv`).
    pub fn new_with_backend(backend: Arc<dyn SystemBackend>) -> Self {
        let (tx_events, rx_events) = crossbeam_channel::unbounded();
        let monitor_kick = crossbeam_channel::bounded(1);

        let rules_dir = std::path::Path::new("assets/catalog");
        let tweaks = load_rules_with_fallback(Some(rules_dir));
        tracing::info!(
            "Loaded {} tweak definitions into state machine",
            tweaks.len()
        );

        let is_elevated = backend.is_elevated();
        let os_info = backend.detect_os().ok();
        // D7: CPU detection (~350 ms cold) runs on a worker started in setup(), so the window
        // appears first; the UI already shows "detecting" while cpu_info is None.
        let cpu_info = None;
        let gpus = backend.detect_gpus();
        let hags_enabled = backend.is_hags_enabled();
        let mpo_disabled = backend.is_mpo_disabled();

        let ledger_path = backend.default_ledger_path();
        let profile_path = backend.default_profile_path();
        let profiles_page = profiles::ProfilesPage::load(&profile_path);
        let prove_before = std::fs::read(prove_file(&ledger_path)).ok().and_then(|b| serde_json::from_slice(&b).ok());

        // A7 / F-11: a ledger that cannot be opened must not look like an empty history.
        let (ledger, ledger_notice) = match StateLedger::new(&ledger_path) {
            Ok(l) => {
                let recovered = l.reconcile_pending().unwrap_or(0);
                let notice = (recovered > 0).then(|| {
                    format!(
                        "{recovered} change(s) were interrupted when WinBlast last closed; they are listed in Backup & Undo and can be undone."
                    )
                });
                (Some(l), notice)
            }
            Err(e) => (
                None,
                Some(format!(
                    "Undo history unavailable: the change ledger could not be opened ({e}). Changes made now cannot be undone from WinBlast."
                )),
            ),
        };
        let ledger_error = ledger.is_none().then(|| ledger_notice.clone()).flatten();
        let unused_history = crate::backend::take_unused_history();
        let ledger_history = ledger
            .as_ref()
            .and_then(|l| l.history_page(LEDGER_PAGE, 0).ok())
            .unwrap_or_default();
        let ledger_active_count = ledger.as_ref().and_then(|l| l.count_active().ok()).unwrap_or(0);

        // Capture lightweight initial metrics without blocking window creation
        let mut initial_sampler = backend.create_metrics_sampler(35);
        let initial_metrics = initial_sampler.sample();

        let initial_baseline = ledger
            .as_ref()
            .and_then(|l| l.get_initial_baseline().ok())
            .flatten();
        let latest_baseline = ledger
            .as_ref()
            .and_then(|l| l.get_latest_baseline().ok())
            .flatten();

        // An unwarmed first sample is a placeholder, not a 0 % reading: start the line empty.
        let cpu_sparkline: Vec<f32> = initial_metrics.measured_cpu_usage().into_iter().collect();
        let ram_sparkline = vec![initial_metrics.ram_percentage];

        let language = Language::default();
        let theme_mode = ThemeMode::default();
        let color_scheme = ColorScheme::default();
        let theme_style = crate::core::theme::UiThemeStyle::default();
        let theme_palette = ThemePalette::new(theme_mode, color_scheme, theme_style);
        let core_parking = backend.detect_core_parking();

        Self {
            backend,
            is_elevated,
            mode: AppMode::Easy,
            engine_mode: EngineMode::Normal,
            active_view: ActiveView::EasyDashboard,
            clean_sub_tab: CleanAppsSubTab::DiskCleaner,
            startup_sub_tab: StartupTasksSubTab::StartupApps,
            sidebar_open: false,
            language,
            theme_mode,
            color_scheme,
            signature_theme: None,
            theme_palette,
            core_parking,
            latest_latency_bench: None,
            latency_before: None,
            latency_after: None,
            is_benchmarking_latency: false,
            tweaks: Arc::new(tweaks),
            scan_results: Vec::new(),
            scan_index: HashMap::new(),
            selected_tweaks: HashSet::new(),
            staged_transitions: HashMap::new(),
            in_flight_tweaks: HashSet::new(),
            restart_pending: HashSet::new(),
            live_note: None,
            explorer_turn: Arc::default(),
            pending_actions: Vec::new(),
            pending_items: Vec::new(),
            inspected_tweak: None,
            search_query: String::new(),
            search_edit: TextEdit::default(),
            last_synced_search: String::new(),
            selected_category: None,
            show_diff_preview: false,
            preview_now: Vec::new(),
            preview_gen: 0,
            os_info,
            cpu_info,
            gpus,
            latency: None,
            hags_enabled,
            mpo_disabled,
            telemetry_audit: None,
            restore_points: Vec::new(),
            ledger_history,
            ledger_path,
            ledger_notice,
            ledger_error,
            unused_history,
            ledger_active_count,
            ledger_refresh_inflight: false,
            ledger_refresh_again: false,
            profile_path,
            active_goal: crate::graph::astar::OptimizationGoal::ultra_gaming(),
            planned_path: None,
            raven_resolutions: Vec::new(),
            scheduled_order: None,
            is_scanning: true,
            scan_worker_inflight: false,
            mutated_during_scan: HashSet::new(),
            is_applying: false,
            is_rolling_back: false,
            hags_inflight: false,
            mpo_inflight: false,
            gpu_msi_inflight: HashSet::new(),
            core_parking_inflight: false,
            core_parking_action_inflight: false,
            thermal_mode: crate::modes::thermal_modes::ThermalMode::Default,
            thermal_auto: false,
            thermal_auto_ceiling: crate::modes::thermal_modes::ThermalMode::Performance,
            thermal_busy: false,
            thermal_steps: Vec::new(),
            thermal_reverted_tweaks: Vec::new(),
            thermal_governor: Default::default(),
            thermal_auto_clocks: None,
            last_batch_report: None,
            show_batch_report: false,
            laptop_override: None,
            prove_before,
            prove_after: None,
            prove_running: false,
            prove_plan: crate::tools::prove::Plan::NORMAL,
            guard_resets: Vec::new(),
            guard_ignored: Default::default(),
            thermal_clock_watch: Default::default(),
            thermal_auto_input: None,
            thermal_guard: Default::default(),
            thermal_guard_temp: None,
            thermal_last_switch: std::time::Instant::now(),
            thermal_last_eval: std::time::Instant::now(),
            thermal_pending: None,
            thermal_caps: Vec::new(),
            calibrating: false,
            calibrate_progress: None,
            calibrate_result: None,
            calibrate_cancel: Arc::default(),
            pawnio_offer: crate::hardware::pawnio_setup::Offer::Installed,
            pawnio_busy: false,
            pawnio_result: None,
            pawnio_dismissed: false,
            pawnio_auto: true,
            show_expert: false,
            agent_window: false,
            pawnio_auto_tried: false,
            pawnio_job_auto: false,
            background: false,
            background_flag: Arc::default(),
            thermal_auto_flag: Arc::default(),
            monitor_kick: monitor_kick.0,
            monitor_kicked: Some(monitor_kick.1),
            thermal_reapply_pending: false,
            rollback_of_thermal: false,
            pending_parking_action: None,
            power_scheme_inflight: false,
            hibernation_inflight: false,
            usb_power_inflight: false,
            telemetry_hosts_inflight: false,
            telemetry_services_inflight: false,
            restore_point_inflight: false,
            baseline_reset_inflight: false,
            pending_post_baseline: false,
            status_spec: StatusMessageSpec::ScanningStart,
            status_message: status_i18n::localize_status(
                language,
                &StatusMessageSpec::ScanningStart,
            ),
            current_epoch: 0,
            show_changelog: false,
            hidden_tweaks: HashSet::new(),
            progress: 0.1,
            progress_message: Some(status_i18n::localize_status(
                language,
                &StatusMessageSpec::ScanningStart,
            )),
            clean_targets: Vec::new(),
            last_clean_report: None,
            installed_appx: Vec::new(),
            selected_appx: HashSet::new(),
            appx_filter_edit: TextEdit::default(),
            winget_filter_edit: TextEdit::default(),
            optional_features: Vec::new(),
            selected_winget: HashSet::new(),
            onedrive_kfm_warning: None,
            clean_apps_busy: false,
            clean_apps_inflight: 0,
            clean_scan_inflight: false,
            appx_scan_inflight: false,
            clean_apps_mutating: false,
            startup_entries: Vec::new(),
            selected_startup_entries: HashSet::new(),
            scheduled_tasks: Vec::new(),
            selected_scheduled_tasks: HashSet::new(),
            live_services: Vec::new(),
            hide_microsoft_tasks: true,
            startup_filter_edit: TextEdit::default(),
            startup_tasks_busy: false,
            startup_tasks_inflight: 0,
            startup_scan_inflight: false,
            startup_mutating: false,
            ram_dimms: Vec::new(),
            storage_volumes: Vec::new(),
            platform_security: None,
            power_schemes: Vec::new(),
            hibernation_status: HibernationStatus::default(),
            wintune: wintune::WinTuneState::default(),
            unattend_opts: UnattendOptions::default(),
            unattend_last_export: None,
            realtime_metrics: Some(initial_metrics),
            cpu_sparkline,
            ram_sparkline,
            initial_baseline,
            latest_baseline,
            telemetry_interval_ms: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(2000)),
            window_icon_attached: false,
            last_interaction_secs: 0.0,
            last_render_secs: 0.0,
            last_cpu_metric: 0.0,
            last_ram_metric: 0.0,
            rx_events,
            tx_events,
            waker: None,

            // v1.1.0 Subsystems
            theme_style,
            bios_info: None,
            is_bios_scanning: false,
            fault_report: None,
            fault_scanning: false,
            fault_action_inflight: false,
            thermal_snapshot: None,
            thermal_view_open: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            monitor_error: None,
            is_thermal_scanning: false,
            disk_report: None,
            is_disk_scanning: false,
            disk_report_at_secs: 0.0,
            disk_trim_inflight: false,
            perf_score: None,
            is_benchmarking_perf: false,
            game_telemetry: crate::tools::gaming_stats::LiveGameTelemetry::default(),
            network_diag: None,
            network_probe_inflight: false,
            network_action_inflight: false,
            dns: dns::DnsPage::default(),
            profiles: profiles_page,
            game_probe_inflight: false,
            game_profiles: crate::tools::game_profiles::GameProfile::catalog(),
            game_profile_inflight: None,
            overlay_inflight: false,
            game_overlay: crate::tools::game_overlay::GameOverlaySettings::default(),
            repair_tasks: crate::tools::windows_repair::RepairTask::all(),
            repair_running: None,
            repair_log: Vec::new(),
            driver_updates: Vec::new(),
            is_driver_scanning: false,
            driver_install_in_flight: None,
            driver_search_edit: TextEdit::default(),
            driver_category_filter: None,
            game_prereqs: Vec::new(),
            is_prereqs_scanning: false,
            prereq_install_in_flight: None,
            prereq_filter_edit: TextEdit::default(),
            auto_tune_plan: None,
            auto_tune_result: None,
            selected_auto_tune_profile: crate::tools::automation::AutoTuneProfile::GamingLowLatency,
            system_health: None,
            system_health_assessment: None,
            maintenance_tasks: Vec::new(),
            ram_settings: crate::core::ram::RamSettings::default(),
            last_ram_report: None,
            ram_processes: None,
            ram_foreground: None,
            ram_snapshot: None,
            ram_procs_loading: false,
            ram_facts: None,
            ram_facts_loading: false,
            ram_auto_state: None,
            ram_auto_inflight: false,
            ram_clock: std::time::Instant::now(),
            ram_auto_checked_secs: None,
            ram_auto_cleaned_secs: None,
            is_running_automation: false,
            is_assessing_health: false,
            maintenance_inflight: false,

            // v1.5.0 Self-Updater, Unified Hubs, and Sorting
            update_status: UpdateStatus::Idle,
            matrix_sort_mode: MatrixSortMode::Default,
            clean_sort_mode: CleanSortMode::SizeDesc,
            startup_sort_mode: StartupSortMode::NameAsc,
            startup_status_filter: StartupStatusFilter::All,
            active_dropdown: ActiveDropdown::None,
            driver_sort_mode: DriverSortMode::UpdatesFirst,
            prereqs_sort_mode: PrereqsSortMode::MissingFirst,
            privacy_sort_mode: PrivacySortMode::UnprotectedFirst,
            gaming_sub_tab: GamingSubTab::LiveMonitor,
            hardware_sub_tab: HardwareSubTab::Specs,
            drivers_sub_tab: DriversSubTab::Drivers,
            repair_sub_tab: RepairSubTab::WindowsRepair,
            current_time_secs: 0.0,
            hud_dismissed_mask: 0,
        }
    }

    /// UI lifecycle setup hook. Captures the window waker and starts async warmup tasks.
    pub fn setup(&mut self, waker: Waker) {
        self.waker = Some(waker.clone());
        self.start_scan();
        self.refresh_platform_inventory();
        self.refresh_restore_points();
        self.refresh_maintenance_tasks();
        self.scan_fault_report_async();
        self.check_thermal_caps_async();
        self.refresh_game_profiles();
        self.refresh_game_overlay();
        self.refresh_latency();
        self.run_telemetry_audit();
        self.check_for_updates();

        if self.cpu_info.is_none() {
            let backend = Arc::clone(&self.backend);
            spawn_guarded_worker(
                self.tx_events.clone(),
                self.waker.clone(),
                |msg| WorkerEvent::StatusUpdate(format!("CPU detection stopped: {msg}")),
                move |tx| {
                    let _ = tx.send(WorkerEvent::CpuDetected(backend.detect_cpu()));
                },
            );
        }

        // Adaptive Task Manager style monitoring worker with live thermal telemetry
        let tx_monitor = self.tx_events.clone();
        let waker_monitor = waker;
        let backend = Arc::clone(&self.backend);
        let interval_holder = Arc::clone(&self.telemetry_interval_ms);
        let thermal_wanted = Arc::clone(&self.thermal_view_open);
        let background = Arc::clone(&self.background_flag);
        let auto_wanted = Arc::clone(&self.thermal_auto_flag);
        let Some(kicked) = self.monitor_kicked.take() else { return };
        let tx_stopped = self.tx_events.clone();
        std::thread::spawn(move || {
            let crashed = run_restarting(std::time::Duration::from_secs(1), || {
                let mut monitor = backend.create_metrics_sampler(35);
                use crossbeam_channel::RecvTimeoutError;
                use std::sync::atomic::Ordering;
                let mut thermal_counter = 0u32;
                let thermal_running = Arc::new(std::sync::atomic::AtomicBool::new(false));
                loop {
                    let hidden = background.load(Ordering::Relaxed);
                    let auto = auto_wanted.load(Ordering::Relaxed);
                    if hidden && !auto {
                        // Nobody looks and nothing is automatic: no wake-ups at all.
                        if kicked.recv().is_err() {
                            break;
                        }
                        continue;
                    }
                    let cpu = if hidden {
                        monitor.sample_cpu()
                    } else {
                        let metrics = monitor.sample();
                        // No per-core values yet = not measured (never a made-up 0 %).
                        let cpu = (!metrics.core_usages.is_empty()).then_some(metrics.cpu_usage);
                        if tx_monitor.send(WorkerEvent::MetricsSnapshot(metrics)).is_err() {
                            break;
                        }
                        cpu
                    };
                    if let (true, Some(cpu)) = (auto, cpu) {
                        let (temp, gpu) = backend.auto_mode_probe();
                        let clocks = Box::new(backend.read_clocks());
                        if tx_monitor.send(WorkerEvent::ThermalAutoSample { cpu, temp, gpu, clocks }).is_err() {
                            break;
                        }
                    }
                    thermal_counter += 1;
                    // D4: thermals (which also probe every disk) only while the page is open, and on
                    // their own thread: a slow sensor must not hold up the load readings.
                    if thermal_counter >= 2
                        && thermal_wanted.load(Ordering::Relaxed)
                        && !thermal_running.swap(true, Ordering::AcqRel)
                    {
                        thermal_counter = 0;
                        let (backend, tx) = (Arc::clone(&backend), tx_monitor.clone());
                        let running = Arc::clone(&thermal_running);
                        std::thread::spawn(move || {
                            let read = std::panic::AssertUnwindSafe(|| backend.read_thermal_snapshot());
                            if let Ok(snapshot) = std::panic::catch_unwind(read) {
                                let _ = tx.send(WorkerEvent::ThermalSnapshot(snapshot));
                            }
                            running.store(false, Ordering::Release);
                        });
                    }
                    waker_monitor();
                    let mut wait = interval_holder.load(Ordering::Relaxed).max(250);
                    if auto {
                        wait = wait.min(500);
                    }
                    if kicked.recv_timeout(std::time::Duration::from_millis(wait))
                        == Err(RecvTimeoutError::Disconnected)
                    {
                        break;
                    }
                }
            });
            if let Some(msg) = crashed {
                let _ = tx_stopped.send(WorkerEvent::MonitorStopped(msg));
            }
        });

        // Ensure native Windows title bar and taskbar inherit official WinBlast icon
        #[cfg(windows)]
        std::thread::spawn(|| {
            for _ in 0..15 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                crate::core::window_icon::attach_window_icon();
            }
        });
    }

    /// Slint & headless lifecycle setup: spawns background monitoring, telemetry, inventory and updates.
    pub fn setup_slint(&mut self) {
        let waker: Waker = std::sync::Arc::new(|| {});
        self.setup(waker);
    }

    /// Slint framework lifecycle poll hook. Drains bounded worker events without requiring UI-toolkit types.
    pub fn poll_headless(&mut self) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64();
        self.current_time_secs = now;
        self.sync_search_state();
        if let Some(notice) = self.ledger_notice.take() {
            self.set_status(notice);
        }
        if !self.unused_history.is_empty() {
            let paths: Vec<String> =
                std::mem::take(&mut self.unused_history).iter().map(|p| p.display().to_string()).collect();
            let text = self.tr_x("UnusedHistory", &[&paths.join(", ")]);
            self.set_status(text);
        }
        self.thermal_view_open.store(
            self.active_view == ActiveView::ThermalMonitor && !self.background,
            std::sync::atomic::Ordering::Relaxed,
        );
        // The heat guard needs readings in every mode that can make real heat.
        let sample = self.thermal_auto
            || self.thermal_mode >= crate::modes::thermal_modes::ThermalMode::Cool
            || self.thermal_guard.base().is_some();
        let auto_changed =
            self.thermal_auto_flag.swap(sample, std::sync::atomic::Ordering::Relaxed) != sample;
        let background_changed = self.background_flag.swap(self.background, std::sync::atomic::Ordering::Relaxed)
            != self.background;
        if auto_changed || background_changed {
            let _ = self.monitor_kick.try_send(());
        }
        self.run_pending_thermal_mode();
        self.schedule_disk_smart_refresh();
        self.ram_auto_tick();
        let processed = self.drain_worker_events_bounded(64);
        processed > 0 || self.is_in_progress() || !self.rx_events.is_empty()
    }

    /// While the Disk Health view is open, re-read SMART every [`DISK_SMART_REFRESH_SECS`]. The tick
    /// only compares timestamps; the IOCTL probe runs on a worker thread (`scan_disk_health_async`).
    pub fn schedule_disk_smart_refresh(&mut self) {
        if self.active_view == ActiveView::DiskHealth
            && !self.background
            && self.disk_report.is_some()
            && !self.is_disk_scanning
            && self.current_time_secs - self.disk_report_at_secs >= DISK_SMART_REFRESH_SECS
        {
            self.scan_disk_health_async();
        }
    }

    /// Synchronize `search_query` and `search_edit.text` so clearing either never resurrects stale text.
    pub fn sync_search_state(&mut self) {
        if self.search_edit.text != self.last_synced_search {
            self.search_query = self.search_edit.text.clone();
            self.last_synced_search = self.search_edit.text.clone();
        } else if self.search_query != self.last_synced_search {
            self.search_edit.text = self.search_query.clone();
            self.last_synced_search = self.search_query.clone();
        }
    }

    /// Record user interaction (mouse move, click, keystroke, view navigation).
    #[inline]
    pub fn record_user_interaction(&mut self) {
        self.last_interaction_secs = self.current_time_secs;
    }


    /// Drain up to `limit` queued worker events.
    pub fn drain_worker_events_bounded(&mut self, limit: usize) -> usize {
        self.sync_search_state();
        let mut count = 0;
        while count < limit {
            let Ok(event) = self.rx_events.try_recv() else {
                break;
            };
            self.apply_worker_event(event);
            count += 1;
        }
        self.reset_hud_dismissal_if_idle();
        count
    }

    /// Synchronously drain all queued worker events (useful for deterministic headless testing).
    pub fn drain_worker_events(&mut self) -> usize {
        self.drain_worker_events_bounded(usize::MAX)
    }

    /// True if any Clean & Apps scan or action worker is still running.
    pub fn is_clean_apps_busy(&self) -> bool {
        self.clean_apps_inflight > 0
    }

    fn sync_clean_apps_busy(&mut self) {
        self.clean_apps_busy = self.clean_apps_inflight > 0;
    }

    /// One bit per kind of background operation that shows the in-progress HUD.
    pub fn busy_mask(&self) -> u32 {
        [
            self.is_scanning,
            self.is_applying,
            self.is_rolling_back,
            self.clean_apps_busy,
            self.startup_tasks_busy,
            self.driver_install_in_flight.is_some(),
            self.prereq_install_in_flight.is_some(),
            self.is_bios_scanning,
            self.is_driver_scanning,
            self.is_thermal_scanning,
            self.is_disk_scanning,
            self.disk_trim_inflight,
            self.repair_running.is_some(),
            self.is_benchmarking_latency,
        ]
        .iter()
        .enumerate()
        .fold(0u32, |m, (i, &busy)| if busy { m | (1 << i) } else { m })
    }

    /// Hide the HUD for the operations running right now (they keep running in the background).
    /// A different operation starting later, or any operation after the app went idle, shows it again.
    pub fn dismiss_progress_hud(&mut self) {
        self.hud_dismissed_mask = self.busy_mask();
    }

    /// Forget a HUD dismissal once nothing is running any more.
    pub fn reset_hud_dismissal_if_idle(&mut self) {
        if self.busy_mask() == 0 {
            self.hud_dismissed_mask = 0;
        }
    }

    /// True if any operation is actively executing in background and progress HUD is not dismissed.
    pub fn is_in_progress(&self) -> bool {
        self.busy_mask() & !self.hud_dismissed_mask != 0
    }

    /// Dynamic status description for the non-blocking header status indicator.
    pub fn in_progress_status(&self) -> String {
        use crate::core::extra_i18n::trf;
        let lang = self.language;
        if self.is_scanning {
            return trf(lang, "HudStatusScanning", &[]);
        }
        if self.is_applying {
            if let Some(ref msg) = self.progress_message {
                return msg.clone();
            }
            return trf(lang, "HudStatusApplying", &[]);
        }
        if self.is_rolling_back {
            return trf(lang, "HudStatusRollingBack", &[]);
        }
        if self.is_bios_scanning {
            return trf(lang, "HudStatusBios", &[]);
        }
        if self.is_driver_scanning {
            return trf(lang, "HudStatusDrivers", &[]);
        }
        if self.is_thermal_scanning {
            return trf(lang, "HudStatusThermal", &[]);
        }
        if self.is_disk_scanning {
            return trf(lang, "HudStatusDisk", &[]);
        }
        if self.disk_trim_inflight {
            return trf(lang, "HudStatusTrim", &[]);
        }
        if let Some(ref id) = self.repair_running {
            return trf(lang, "HudStatusRepair", &[id.as_str()]);
        }
        if self.clean_apps_busy {
            return trf(lang, "HudStatusCleanApps", &[]);
        }
        if self.startup_tasks_busy {
            return trf(lang, "HudStatusStartup", &[]);
        }
        if let Some(ref d) = self.driver_install_in_flight {
            return trf(lang, "HudStatusDriverInstall", &[d.as_str()]);
        }
        if let Some(ref p) = self.prereq_install_in_flight {
            return trf(lang, "HudStatusPrereqInstall", &[p.as_str()]);
        }
        if self.is_benchmarking_latency {
            return trf(lang, "HudStatusLatency", &[]);
        }
        trf(lang, "HudStatusBackground", &[])
    }

    fn sync_startup_tasks_busy(&mut self) {
        self.startup_tasks_busy = self.startup_tasks_inflight > 0;
    }

    /// Rebuild `scan_index` HashMap for O(1) per-card lookup during rendering.
    pub fn rebuild_scan_index(&mut self) {
        self.scan_index.clear();
        self.scan_index.reserve(self.scan_results.len());
        for (i, r) in self.scan_results.iter().enumerate() {
            self.scan_index.insert(r.tweak_id.clone(), i);
        }
    }

    /// O(1) lookup of a scanned tweak result by ID.
    #[inline]
    pub fn get_tweak_scan(&self, tweak_id: &str) -> Option<&ScanResult> {
        self.scan_index
            .get(tweak_id)
            .and_then(|&i| self.scan_results.get(i))
    }

    /// Process a typed worker event from a background thread.
    pub fn apply_worker_event(&mut self, event: WorkerEvent) {
        match event {
            WorkerEvent::ScanCompleted { epoch, results } => {
                if epoch == self.current_epoch {
                    self.is_scanning = false;
                    self.scan_worker_inflight = false;
                    if self.mutated_during_scan.is_empty() {
                        self.scan_results = results;
                    } else {
                        let mut merged = Vec::with_capacity(results.len());
                        for r in results {
                            if self.mutated_during_scan.contains(&r.tweak_id) {
                                if let Some(existing) = self.get_tweak_scan(&r.tweak_id) {
                                    merged.push(existing.clone());
                                    continue;
                                }
                            }
                            merged.push(r);
                        }
                        self.scan_results = merged;
                        self.mutated_during_scan.clear();
                    }
                    self.rebuild_scan_index();
                    self.check_guard();
                    self.progress = self.optimization_progress();
                    self.progress_message = None;
                    self.set_status_spec(StatusMessageSpec::ScanCompleted(self.scan_results.len()));
                    if let Some(note) = self.live_note.take() {
                        self.set_status(note);
                    }

                    if self.initial_baseline.is_none() {
                        // A baseline needs real process and thread counts, never a placeholder.
                        let counted = self.realtime_metrics.as_ref().is_some_and(|m| {
                            m.measured_process_count().is_some() && m.measured_thread_count().is_some()
                        });
                        if let (true, Ok(l), Some(ref m)) =
                            (counted, StateLedger::new(&self.ledger_path), &self.realtime_metrics)
                        {
                            let opt_count = self
                                .scan_results
                                .iter()
                                .filter(|r| r.current_state == TweakState::AlreadyOptimized)
                                .count();
                            if l.save_baseline(
                                m.total_ram_mb,
                                m.used_ram_mb,
                                m.process_count,
                                m.thread_count,
                                m.timer_resolution_ns,
                                opt_count,
                                "Initial Pre-Optimization",
                            )
                            .is_ok()
                            {
                                self.initial_baseline = l.get_initial_baseline().ok().flatten();
                            }
                        }
                    }

                    if self.pending_post_baseline {
                        self.pending_post_baseline = false;
                        self.record_current_baseline("Post-Optimization");
                    }
                    self.resume_profile_switch();
                }
            }
            WorkerEvent::ScanFailed { epoch, error } => {
                if epoch == self.current_epoch {
                    self.is_scanning = false;
                    self.scan_worker_inflight = false;
                    self.mutated_during_scan.clear();
                    self.pending_post_baseline = false;
                    self.progress_message = None;
                    self.profiles.waiting = None;
                    self.set_status_spec(StatusMessageSpec::ScanFailed(error));
                }
            }
            WorkerEvent::SingleTweakUpdated {
                epoch,
                tweak_id,
                result,
            } => {
                self.in_flight_tweaks.remove(&tweak_id);
                let removed_sel = self.selected_tweaks.remove(&tweak_id);
                let removed_staged = self.staged_transitions.remove(&tweak_id).is_some();
                if removed_sel || removed_staged {
                    self.refresh_pending_actions();
                }
                // Newer than whatever a scan that is still running has read, whatever its epoch.
                let _ = epoch;
                {
                    if self.scan_worker_inflight {
                        self.mutated_during_scan.insert(tweak_id.clone());
                    }
                    if let Some(&pos) = self.scan_index.get(&tweak_id) {
                        if pos < self.scan_results.len() {
                            self.scan_results[pos] = result;
                        }
                    } else {
                        let pos = self.scan_results.len();
                        self.scan_index.insert(tweak_id.clone(), pos);
                        self.scan_results.push(result);
                    }
                    self.progress = self.optimization_progress();
                    self.refresh_ledger();
                    self.set_status_spec(StatusMessageSpec::InstantCompleted(tweak_id.clone()));
                    if !self.core_parking_inflight {
                        self.refresh_core_parking();
                    }
                }
            }
            WorkerEvent::SingleTweakFailed {
                epoch,
                tweak_id,
                error,
            } => {
                // Guaranteed removal prevents permanent switch deadlock on IO/registry errors or panics
                self.in_flight_tweaks.remove(&tweak_id);
                // Also after a scan started meanwhile: the user has to learn about a failure.
                let _ = epoch;
                self.set_status_spec(StatusMessageSpec::InstantFailed { tweak_id, err: error });
            }
            WorkerEvent::BatchReported(report) => {
                for (id, outcome) in &report.results {
                    if matches!(outcome, crate::executor::engine::TweakOutcome::Applied { .. }) {
                        self.guard_ignored.remove(id);
                    }
                }
                self.show_batch_report = report.results.len() >= 2
                    || report.results.iter().any(|(_, o)| !matches!(o, crate::executor::engine::TweakOutcome::Applied { verified: true, .. }));
                self.last_batch_report = Some(*report);
            }
            WorkerEvent::ProveMeasured { after, set } => {
                self.prove_running = false;
                if after {
                    self.prove_after = Some(set);
                } else {
                    if let Ok(json) = serde_json::to_vec(&set) {
                        if let Err(e) = std::fs::write(prove_file(&self.ledger_path), json) {
                            tracing::warn!("could not save the Prove it measurement: {e}");
                        }
                    }
                    self.prove_before = Some(set);
                    self.prove_after = None;
                }
            }
            WorkerEvent::ProveFailed(msg) => {
                self.prove_running = false;
                self.set_status_spec(StatusMessageSpec::ActionMessage(format!("Prove it: {msg}")));
            }
            WorkerEvent::PreviewNow { gen, texts } => {
                if gen == self.preview_gen {
                    self.preview_now = texts;
                }
            }
            WorkerEvent::OffUnrecorded(ids) => {
                let names: Vec<&str> = ids
                    .iter()
                    .map(|id| {
                        let fallback = self.tweaks.iter().find(|t| &t.id == id).map_or(id.as_str(), |t| t.title.as_str());
                        self.tweak_title(id, fallback)
                    })
                    .collect();
                // Shown after the scan that follows, which replaces the status line.
                self.live_note = Some(self.tr_x("OffNoRecord", &[&names.join(", ")]));
            }
            WorkerEvent::GuardActive(active) => {
                self.guard_resets =
                    crate::executor::guard::find_resets(&active, &self.scan_results, &self.tweaks, &self.guard_ignored);
            }
            WorkerEvent::ApplyCompleted(res) => {
                self.is_applying = false;
                self.progress = self.optimization_progress();
                self.progress_message = None;
                match res {
                    Ok(count) => {
                        self.set_status_spec(StatusMessageSpec::BatchCompleted(count));
                        self.selected_tweaks.clear();
                        self.staged_transitions.clear();
                        self.refresh_pending_actions();
                        self.refresh_ledger();
                        self.pending_post_baseline = true;
                        if !self.core_parking_inflight {
                            self.refresh_core_parking();
                        }
                        self.force_scan();
                    }
                    Err(e) => {
                        // Part of the batch may have happened: show what is really there.
                        self.refresh_ledger();
                        self.force_scan();
                        self.set_status_spec(StatusMessageSpec::BatchFailed(e));
                        // Shown again after the scan, which replaces the line.
                        self.live_note = Some(self.status_message.clone());
                    }
                }
            }
            WorkerEvent::MetricsSnapshot(metrics) => {
                self.reapply_thermal_mode_once();
                // O(1) in-place rolling sparkline update without memory reallocation.
                // Only measured CPU values enter the line (no 0 % while the sampler warms up).
                if let Some(cpu) = metrics.measured_cpu_usage() {
                    if self.cpu_sparkline.len() >= 35 {
                        self.cpu_sparkline.rotate_left(1);
                        if let Some(last) = self.cpu_sparkline.last_mut() {
                            *last = cpu;
                        }
                    } else {
                        self.cpu_sparkline.push(cpu);
                    }
                }

                if self.ram_sparkline.len() >= 35 {
                    self.ram_sparkline.rotate_left(1);
                    if let Some(last) = self.ram_sparkline.last_mut() {
                        *last = metrics.ram_percentage;
                    }
                } else {
                    self.ram_sparkline.push(metrics.ram_percentage);
                }

                // Measured values only; the power policy never overrides a measured parked flag.
                self.core_parking.apply_live_metrics(&metrics);

                self.realtime_metrics = Some(metrics);
            }
            WorkerEvent::RestorePointsLoaded(points) => {
                self.restore_points = points;
            }
            WorkerEvent::RestorePointCreated(res) => {
                self.restore_point_inflight = false;
                match res {
                    Ok(()) => {
                        self.set_status_spec(StatusMessageSpec::RestorePointCreated);
                        self.refresh_restore_points();
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::RestorePointFailed(e));
                    }
                }
            }
            WorkerEvent::WinTune { generation, data, outcome } => self.on_wintune_event(generation, data, outcome),
            WorkerEvent::RollbackCompleted(res) => {
                self.is_rolling_back = false;
                if self.active_view == ActiveView::WinTune {
                    self.scan_wintune_async();
                }
                if std::mem::take(&mut self.rollback_of_thermal) && res.is_ok() {
                    self.sync_thermal_mode_with_ledger();
                }
                if self.dns.now.is_some() {
                    self.load_dns_async();
                }
                match res {
                    Ok(refresh) => {
                        self.gpus = refresh.gpus;
                        self.hags_enabled = refresh.hags_enabled;
                        self.mpo_disabled = refresh.mpo_disabled;
                        self.core_parking = refresh.core_parking;
                        self.power_schemes = refresh.power_schemes;
                        self.hibernation_status = refresh.hibernation_status;
                        self.set_status_spec(StatusMessageSpec::RollbackCompleted);
                        self.refresh_ledger();
                        if !self.core_parking_inflight {
                            self.refresh_core_parking();
                        }
                        if refresh.needs_tweak_rescan {
                            self.force_scan();
                        }
                        if refresh.needs_telemetry_audit {
                            self.run_telemetry_audit();
                        }
                        if refresh.needs_startup_refresh {
                            self.scan_startup_and_tasks_async();
                        }
                        if refresh.needs_features_refresh {
                            self.scan_appx_and_features_async();
                        }
                    }
                    Err(e) => {
                        self.refresh_ledger();
                        self.force_scan();
                        self.set_status_spec(StatusMessageSpec::RollbackFailed(e));
                        // Shown again after the scan, which replaces the line.
                        self.live_note = Some(self.status_message.clone());
                    }
                }
            }
            WorkerEvent::GpuMsiUpdated {
                pnp_id,
                result,
                gpus,
            } => {
                self.gpu_msi_inflight.remove(&pnp_id);
                match result {
                    Ok(()) => {
                        if let Some(gpus) = gpus {
                            self.gpus = gpus;
                        }
                        self.set_status_spec(StatusMessageSpec::GpuMsiUpdated);
                        self.refresh_ledger();
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::GpuMsiFailed(e));
                    }
                }
            }
            WorkerEvent::LatencyUpdated(snap) => {
                self.latency = Some(snap);
            }
            WorkerEvent::TelemetryAuditCompleted(audit) => {
                self.telemetry_audit = Some(audit);
            }
            WorkerEvent::LatencyBenchmarkCompleted(bench) => {
                self.is_benchmarking_latency = false;
                if self.latency_before.is_none() {
                    self.latency_before = Some(bench.clone());
                } else {
                    self.latency_after = Some(bench.clone());
                }
                self.latest_latency_bench = Some(bench);
                self.set_status_spec(StatusMessageSpec::LatencyBenchmarkCompleted);
            }
            WorkerEvent::LatencyBenchmarkFailed(err) => {
                self.is_benchmarking_latency = false;
                self.set_status_spec(StatusMessageSpec::LatencyBenchmarkFailed(err));
            }
            WorkerEvent::CoreParkingUpdated(state) => {
                self.core_parking_inflight = false;
                self.core_parking = state;
                self.refresh_ledger();
                self.run_pending_parking_action();
            }
            WorkerEvent::ThermalModeApplied { mode, manual, outcome } => {
                use crate::modes::thermal_modes::StepStatus;
                self.thermal_busy = false;
                let failed = outcome.steps.iter().any(|s| matches!(s.status, StepStatus::Failed(_)));
                let all_failed = !outcome.steps.is_empty()
                    && outcome.steps.iter().all(|s| matches!(s.status, StepStatus::Failed(_)));
                if !all_failed {
                    self.thermal_mode = mode;
                }
                if manual {
                    let mut list: Vec<String> = self
                        .thermal_reverted_tweaks
                        .iter()
                        .filter(|id| !outcome.reapplied.contains(id))
                        .cloned()
                        .collect();
                    list.extend(outcome.reverted.iter().cloned());
                    list.sort();
                    list.dedup();
                    self.thermal_reverted_tweaks = list;
                }
                let tweaks_changed = !outcome.reverted.is_empty() || !outcome.reapplied.is_empty();
                self.thermal_steps = outcome.steps;
                self.refresh_ledger();
                if tweaks_changed {
                    self.force_scan();
                }
                if !self.core_parking_inflight && !self.background {
                    self.refresh_core_parking();
                }
                // Automatic switches often; the page shows the mode, so no message for each one.
                if manual || failed {
                    let name = self.tr_x(&format!("ThermalMode{}", mode.key()), &[]);
                    self.set_status_spec(StatusMessageSpec::Raw(if failed {
                        self.tr_x("ThermalModePartly", &[&name])
                    } else {
                        self.tr_x("ThermalModeDone", &[&name])
                    }));
                }
                if tweaks_changed {
                    let ids: Vec<String> =
                        outcome.reverted.into_iter().chain(outcome.reapplied).collect();
                    self.on_live_refreshed(&ids, outcome.live, 0);
                }
                self.run_pending_thermal_mode();
            }
            WorkerEvent::ThermalAutoSample { cpu, temp, gpu, clocks } => {
                self.reapply_thermal_mode_once();
                self.on_thermal_auto_sample(cpu, temp, gpu, &clocks);
            }
            WorkerEvent::CoreParkingRefreshFailed(err) => {
                self.core_parking_inflight = false;
                tracing::warn!("{err}");
                self.run_pending_parking_action();
            }
            WorkerEvent::CoreParkingActionCompleted { state, msg } => {
                self.core_parking_inflight = false;
                self.core_parking_action_inflight = false;
                if let Some(st) = state {
                    self.core_parking = st;
                }
                match msg {
                    Ok(ok) => {
                        self.refresh_ledger();
                        let restoring = ok.contains("restor")
                            || ok.contains("Restor")
                            || ok.contains("Stock")
                            || ok.contains("stock");
                        if restoring {
                            self.set_status_spec(StatusMessageSpec::CoreParkingRestored);
                        } else {
                            self.set_status_spec(StatusMessageSpec::CoreParkingUnparked);
                        }
                        self.force_scan();
                    }
                    Err(err) => {
                        let restoring = err.contains("restor") || err.contains("Restor");
                        self.set_status_spec(StatusMessageSpec::CoreParkingFailed {
                            restoring,
                            err,
                        });
                    }
                }
            }
            WorkerEvent::HagsUpdated { enable, result } => {
                self.hags_inflight = false;
                match result {
                    Ok(()) => {
                        self.hags_enabled = enable;
                        self.refresh_ledger();
                        self.set_status_spec(StatusMessageSpec::HagsUpdated(enable));
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::HagsFailed(e));
                    }
                }
            }
            WorkerEvent::MpoUpdated { disable, result } => {
                self.mpo_inflight = false;
                match result {
                    Ok(()) => {
                        self.mpo_disabled = disable;
                        self.refresh_ledger();
                        self.set_status_spec(StatusMessageSpec::MpoUpdated(disable));
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::MpoFailed(e));
                    }
                }
            }
            WorkerEvent::TelemetryHostsBlocked(res) => {
                self.telemetry_hosts_inflight = false;
                match res {
                    Ok(count) => {
                        self.refresh_ledger();
                        self.set_status_spec(StatusMessageSpec::HostsBlocked(count));
                        self.run_telemetry_audit();
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::HostsFailed(e));
                    }
                }
            }
            WorkerEvent::TelemetryServicesNeutralized(res) => {
                self.telemetry_services_inflight = false;
                match res {
                    Ok(disabled_count) => {
                        self.refresh_ledger();
                        self.set_status_spec(StatusMessageSpec::TelemetryServicesNeutralized(
                            disabled_count,
                        ));
                        self.run_telemetry_audit();
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::TelemetryServicesFailed(e));
                    }
                }
            }
            WorkerEvent::CleanTargetsScanned(mut targets) => {
                self.clean_scan_inflight = false;
                self.clean_apps_inflight = self.clean_apps_inflight.saturating_sub(1);
                self.sync_clean_apps_busy();
                if !self.clean_targets.is_empty() {
                    for t in &mut targets {
                        if let Some(prev) = self.clean_targets.iter().find(|p| p.kind == t.kind) {
                            t.selected = prev.selected;
                        }
                    }
                }
                self.clean_targets = targets;
                let mb = self
                    .clean_targets
                    .iter()
                    .map(|t| t.reclaimable_bytes)
                    .sum::<u64>() as f64
                    / (1024.0 * 1024.0);
                self.set_status_spec(StatusMessageSpec::DiskScanned {
                    count: self.clean_targets.len(),
                    mb,
                });
            }
            WorkerEvent::CleanScanFailed(err) => {
                self.clean_scan_inflight = false;
                self.clean_apps_inflight = self.clean_apps_inflight.saturating_sub(1);
                self.sync_clean_apps_busy();
                self.set_status_spec(StatusMessageSpec::DiskScanFailed(err));
            }
            WorkerEvent::CleanExecuted(res) => {
                self.clean_apps_mutating = false;
                self.clean_apps_inflight = self.clean_apps_inflight.saturating_sub(1);
                self.sync_clean_apps_busy();
                match res {
                    Ok(report) => {
                        let mb = report.total_freed_bytes as f64 / (1024.0 * 1024.0);
                        self.set_status_spec(StatusMessageSpec::DiskCleaned {
                            mb,
                            files: report.total_deleted_files as usize,
                            skipped: report.total_skipped_locked as usize,
                        });
                        self.last_clean_report = Some(report);
                        self.refresh_ledger();
                        self.scan_clean_targets_async();
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::DiskCleanFailed(e));
                    }
                }
            }
            WorkerEvent::AppxAndFeaturesLoaded {
                appx,
                features,
                kfm_warn,
            } => {
                self.appx_scan_inflight = false;
                self.clean_apps_inflight = self.clean_apps_inflight.saturating_sub(1);
                self.sync_clean_apps_busy();
                self.installed_appx = appx;
                self.optional_features = features;
                self.onedrive_kfm_warning = kfm_warn;
                self.selected_appx
                    .retain(|id| self.installed_appx.iter().any(|p| &p.family_name == id));
                self.set_status_spec(StatusMessageSpec::AppxFeatureScanned {
                    appx: self.installed_appx.len(),
                    features: self.optional_features.len(),
                });
            }
            WorkerEvent::AppxScanFailed(err) => {
                self.appx_scan_inflight = false;
                self.clean_apps_inflight = self.clean_apps_inflight.saturating_sub(1);
                self.sync_clean_apps_busy();
                self.set_status_spec(StatusMessageSpec::AppxFeatureScanFailed(err));
            }
            WorkerEvent::AppxBatchRemoved(res) => {
                self.clean_apps_mutating = false;
                self.clean_apps_inflight = self.clean_apps_inflight.saturating_sub(1);
                self.sync_clean_apps_busy();
                match res {
                    Ok(n) => {
                        self.selected_appx.clear();
                        self.refresh_ledger();
                        self.set_status_spec(StatusMessageSpec::AppxUninstalled(n));
                        self.scan_appx_and_features_async();
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::AppxUninstallFailed(e));
                    }
                }
            }
            WorkerEvent::FeatureToggled { name, result } => {
                self.clean_apps_mutating = false;
                self.clean_apps_inflight = self.clean_apps_inflight.saturating_sub(1);
                self.sync_clean_apps_busy();
                match result {
                    Ok(new_state) => {
                        let req_prefix = name.split_once("~~~~").map(|(p, _)| p).unwrap_or(&name);
                        if let Some(f) = self.optional_features.iter_mut().find(|f| {
                            f.name.eq_ignore_ascii_case(&name)
                                || f.name
                                    .split_once("~~~~")
                                    .map(|(p, _)| p)
                                    .unwrap_or(&f.name)
                                    .eq_ignore_ascii_case(req_prefix)
                        }) {
                            f.state = new_state;
                        }
                        self.refresh_ledger();
                        self.set_status_spec(StatusMessageSpec::FeatureUpdated {
                            name,
                            enabled: new_state == FeatureInstallState::Enabled,
                        });
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::FeatureUpdateFailed {
                            name,
                            err: e,
                        });
                    }
                }
            }
            WorkerEvent::OneDriveEdgeResult(res) => {
                self.clean_apps_mutating = false;
                self.clean_apps_inflight = self.clean_apps_inflight.saturating_sub(1);
                self.sync_clean_apps_busy();
                match res {
                    Ok(msg) => {
                        self.refresh_ledger();
                        self.set_status_spec(StatusMessageSpec::ActionMessage(msg));
                        self.scan_appx_and_features_async();
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::ActionMessage(e));
                    }
                }
            }
            WorkerEvent::WinGetInstallResult(res) => {
                self.clean_apps_mutating = false;
                self.clean_apps_inflight = self.clean_apps_inflight.saturating_sub(1);
                self.sync_clean_apps_busy();
                match res {
                    Ok(msg) => {
                        self.selected_winget.clear();
                        self.set_status_spec(StatusMessageSpec::ActionMessage(msg));
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::WinGetFailed(e));
                    }
                }
            }
            WorkerEvent::StartupAndTasksLoaded {
                startup,
                tasks,
                services,
            } => {
                self.startup_scan_inflight = false;
                self.startup_tasks_inflight = self.startup_tasks_inflight.saturating_sub(1);
                self.sync_startup_tasks_busy();
                self.startup_entries = startup;
                self.scheduled_tasks = tasks;
                self.live_services = services;
                // Entries that are gone cannot stay selected.
                let startup = &self.startup_entries;
                self.selected_startup_entries.retain(|id| startup.iter().any(|e| &e.id == id));
                let tasks = &self.scheduled_tasks;
                self.selected_scheduled_tasks.retain(|p| tasks.iter().any(|t| &t.task_path == p));
                self.set_status_spec(StatusMessageSpec::StartupScanned {
                    startup: self.startup_entries.len(),
                    tasks: self.scheduled_tasks.len(),
                    services: self.live_services.len(),
                });
            }
            WorkerEvent::StartupScanFailed(err) => {
                self.startup_scan_inflight = false;
                self.startup_tasks_inflight = self.startup_tasks_inflight.saturating_sub(1);
                self.sync_startup_tasks_busy();
                self.set_status_spec(StatusMessageSpec::StartupScanFailed(err));
            }
            WorkerEvent::StartupEntryToggled(res)
            | WorkerEvent::ScheduledTaskRunResult(res)
            | WorkerEvent::ServiceLiveUpdated(res) => {
                self.startup_mutating = false;
                self.startup_tasks_inflight = self.startup_tasks_inflight.saturating_sub(1);
                self.sync_startup_tasks_busy();
                match res {
                    Ok(msg) => {
                        self.refresh_ledger();
                        self.set_status_spec(StatusMessageSpec::ActionMessage(msg));
                        self.scan_startup_and_tasks_async();
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::ActionMessage(e));
                    }
                }
            }
            WorkerEvent::PlatformInventoryLoaded {
                dimms,
                volumes,
                sec,
                schemes,
                hib,
            } => {
                self.ram_dimms = dimms;
                self.storage_volumes = volumes;
                self.platform_security = Some(sec);
                self.power_schemes = schemes;
                self.hibernation_status = hib;
            }
            WorkerEvent::PowerActionCompleted {
                kind,
                schemes,
                hib,
                msg,
            } => {
                match kind {
                    PowerActionKind::Scheme => self.power_scheme_inflight = false,
                    PowerActionKind::Hibernation => self.hibernation_inflight = false,
                    PowerActionKind::UsbPower => self.usb_power_inflight = false,
                }
                self.power_schemes = schemes;
                self.hibernation_status = hib;
                self.refresh_ledger();
                if msg.is_ok() {
                    if !self.core_parking_inflight {
                        self.refresh_core_parking();
                    }
                    self.force_scan();
                }
                match msg {
                    Ok(ok) => self.set_status_spec(StatusMessageSpec::ActionMessage(ok)),
                    Err(err) => self.set_status_spec(StatusMessageSpec::PowerPlanError(err)),
                }
            }
            WorkerEvent::LiveRefreshed { ids, outcome, skipped } => {
                self.on_live_refreshed(&ids, outcome, skipped);
            }
            WorkerEvent::ExplorerRestarted(res) => match res {
                Ok(_) => self.set_status_spec(StatusMessageSpec::ExplorerRestartedOk),
                Err(err) => self.set_status_spec(StatusMessageSpec::ExplorerRestartError(err)),
            },
            WorkerEvent::BaselineReset(res) => {
                self.baseline_reset_inflight = false;
                match res {
                    Ok((initial, latest)) => {
                        self.initial_baseline = initial;
                        self.latest_baseline = latest;
                        self.set_status_spec(StatusMessageSpec::BaselineResetCompleted);
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::BaselineResetFailed(e));
                    }
                }
            }
            WorkerEvent::StatusUpdate(msg) => {
                self.set_status_spec(StatusMessageSpec::Raw(msg));
            }
            WorkerEvent::PerfBenchmarkCompleted(score) => {
                self.perf_score = Some(score);
                self.is_benchmarking_perf = false;
                self.set_status("Performance benchmark completed.");
            }
            WorkerEvent::UpdateCheckCompleted(res) => {
                match res {
                    Ok(Some(info)) => {
                        let tag = info.tag_name.clone();
                        self.update_status = UpdateStatus::Available(info);
                        self.set_status_spec(StatusMessageSpec::Raw(format!(
                            "New release {tag} found! Downloading update..."
                        )));
                        // Auto-download and replace as requested
                        self.download_and_install_update();
                    }
                    Ok(None) => {
                        self.update_status = UpdateStatus::UpToDate;
                        self.set_status("WinBlast0 is up to date.");
                    }
                    Err(e) => {
                        self.update_status = UpdateStatus::Failed(e.clone());
                        self.set_status_spec(StatusMessageSpec::Raw(format!(
                            "Update check failed: {e}"
                        )));
                    }
                }
            }
            WorkerEvent::UpdateDownloadCompleted(res) => match res {
                Ok(path) => {
                    self.update_status = UpdateStatus::ReadyToRestart {
                        new_binary_path: path.clone(),
                    };
                    // B2: never install without the user's click (Dashboard "Restart").
                    self.set_status(
                        "Update downloaded and its signature verified. Click Restart on the Dashboard to install it.",
                    );
                }
                Err(e) => {
                    self.update_status = UpdateStatus::Failed(e.clone());
                    self.set_status_spec(StatusMessageSpec::Raw(format!(
                        "Update download failed: {e}"
                    )));
                }
            },
            WorkerEvent::ThermalSnapshot(snapshot) => {
                self.thermal_snapshot = Some(snapshot);
                self.is_thermal_scanning = false;
            }
            WorkerEvent::ThermalCaps(caps, offer) => {
                self.thermal_caps = caps;
                self.pawnio_offer = offer;
                self.maybe_auto_install_pawnio();
            }
            WorkerEvent::CalibrateProgress(i, n) => self.calibrate_progress = Some((i, n)),
            WorkerEvent::CalibrateDone(res) => {
                self.calibrating = false;
                self.calibrate_progress = None;
                if let Ok(c) = &res {
                    // Saved with the next settings sync (the snapshot reads it back).
                    crate::modes::thermal_modes::set_calibration(Some(c.clone()));
                    // The current mode takes its new cap at once (the calibration put the old one back).
                    let mode = self.thermal_mode;
                    if mode != crate::modes::thermal_modes::ThermalMode::Default {
                        self.start_thermal_mode(mode, false);
                    }
                }
                self.calibrate_result = Some(res);
            }
            WorkerEvent::PawnioDone(res) => {
                self.pawnio_busy = false;
                if res.is_ok() {
                    self.pawnio_offer = crate::hardware::pawnio_setup::Offer::Installed;
                    self.scan_thermal_snapshot_async();
                    if self.pawnio_job_auto {
                        let text = self.tr_x("PawnioAutoInstalled", &[]);
                        self.set_status(text);
                    }
                }
                self.pawnio_job_auto = false;
                self.pawnio_result = Some(res);
            }
            WorkerEvent::PawnioRemoved(res) => {
                self.pawnio_busy = false;
                self.pawnio_result = None;
                let text = match &res {
                    Ok(()) => {
                        // Switched off on purpose: no install card either.
                        self.pawnio_dismissed = true;
                        self.pawnio_offer = crate::hardware::pawnio_setup::offer();
                        self.tr_x("PawnioRemoved", &[])
                    }
                    Err(e) => self.tr_x("PawnioRemoveFailed", &[e]),
                };
                self.set_status(text);
            }
            WorkerEvent::LedgerLoaded(res) => {
                self.ledger_refresh_inflight = false;
                match res {
                    Ok((rows, active)) => {
                        self.ledger_history = rows;
                        self.ledger_active_count = active;
                    }
                    Err(e) => self.set_status(format!("Undo history could not be read: {e}")),
                }
                if std::mem::take(&mut self.ledger_refresh_again) {
                    self.refresh_ledger();
                }
            }
            WorkerEvent::CpuDetected(info) => {
                self.cpu_info = Some(info);
            }
            WorkerEvent::MonitorStopped(msg) => {
                self.set_status(format!("Live telemetry stopped and is no longer updating: {msg}"));
                self.monitor_error = Some(msg);
            }
            WorkerEvent::BiosInfoLoaded(info) => {
                self.bios_info = Some(info);
                self.is_bios_scanning = false;
            }
            WorkerEvent::DiskReportLoaded(report) => {
                self.disk_report = Some(report);
                self.is_disk_scanning = false;
                self.disk_report_at_secs = self.current_time_secs;
            }
            WorkerEvent::HealthAssessFailed(error) => {
                self.is_assessing_health = false;
                self.set_status(format!("Health assessment failed: {error}"));
            }
            WorkerEvent::HealthAssessed(assessment) => {
                self.is_assessing_health = false;
                self.system_health = Some(assessment.clone());
                self.system_health_assessment = Some(assessment);
            }
            WorkerEvent::RamCleaned(report) => {
                self.is_running_automation = false;
                if let Some(line) = crate::core::ram::report_lines(&report, self.language).first() {
                    self.set_status(line.clone());
                }
                self.last_ram_report = Some(report);
                // The lists and working sets changed: read them again.
                self.refresh_ram_processes();
            }
            WorkerEvent::RamProcessesLoaded { procs, foreground, snapshot } => {
                self.ram_procs_loading = false;
                self.ram_processes = Some(procs);
                self.ram_foreground = foreground;
                self.ram_snapshot = Some(snapshot);
            }
            WorkerEvent::RamFactsLoaded(facts) => {
                self.ram_facts_loading = false;
                self.ram_facts = Some(facts);
            }
            WorkerEvent::RamAutoChecked { decision, report, snapshot } => {
                self.ram_auto_inflight = false;
                self.ram_snapshot = Some(snapshot);
                if let Some(report) = report {
                    self.ram_auto_cleaned_secs = Some(self.ram_clock.elapsed().as_secs());
                    self.last_ram_report = Some(report);
                }
                self.ram_auto_state = Some(decision);
            }
            WorkerEvent::RamOldTaskRemoved(res) => match res {
                Ok(true) => {
                    let text = self.tr_x("RamOldTaskRemoved", &[]);
                    self.set_status(text);
                    self.refresh_maintenance_tasks();
                }
                Ok(false) => {}
                Err(e) => {
                    let text = self.tr_x("RamOldTaskNotRemoved", &[&e]);
                    self.set_status(text);
                }
            },
            WorkerEvent::MaintenanceTasksLoaded { tasks, error } => {
                self.maintenance_inflight = false;
                self.maintenance_tasks = tasks;
                if let Some(e) = error {
                    self.set_status(format!("Maintenance task update failed: {e}"));
                }
            }
            WorkerEvent::FaultReportLoaded(report) => {
                self.fault_scanning = false;
                self.fault_report = Some(report);
            }
            WorkerEvent::FaultActionDone(res) => {
                self.fault_action_inflight = false;
                match res {
                    Ok(msg) => self.set_status(msg),
                    Err(e) => self.set_status(format!("Remediation failed: {e}")),
                }
                self.scan_fault_report_async();
            }
            WorkerEvent::RepairStepDone { id, result, finished } => {
                match result {
                    Ok(msg) => {
                        self.repair_log.push(format!("✓ [{id}] {msg}"));
                        self.set_status(format!("{}: {id}", self.tr_v(crate::core::view_i18n::ViewTextKey::RepairDonePrefix)));
                    }
                    Err(err) => {
                        self.repair_log.push(format!("✖ [{id}] Error: {err}"));
                        self.set_status(format!("{}: {err}", self.tr_v(crate::core::view_i18n::ViewTextKey::RepairErrPrefix)));
                    }
                }
                if finished {
                    self.repair_running = None;
                }
            }
            WorkerEvent::NetworkProbed(diag) => {
                self.network_probe_inflight = false;
                self.network_diag = Some(diag);
            }
            WorkerEvent::NetworkActionDone(res) => {
                self.network_action_inflight = false;
                match res {
                    Ok(msg) => self.set_status(msg),
                    Err(e) => self.set_status(format!("Network action failed: {e}")),
                }
            }
            WorkerEvent::Dns(report) => self.on_dns_event(*report),
            WorkerEvent::ProfileSwitched(done) => self.on_profile_switched(*done),
            WorkerEvent::GameTelemetryProbed(t) => {
                self.game_probe_inflight = false;
                self.game_telemetry = t;
            }
            WorkerEvent::GameProfilesLoaded { profiles, message } => {
                self.game_profile_inflight = None;
                self.game_profiles = profiles;
                if let Some(m) = message {
                    self.refresh_ledger();
                    self.set_status(m);
                }
            }
            WorkerEvent::GameOverlayLoaded { settings, error } => {
                self.overlay_inflight = false;
                self.game_overlay = settings;
                if let Some(e) = error {
                    self.set_status(format!("Overlay setting failed: {e}"));
                }
            }
            WorkerEvent::PrereqsScanned(items) => {
                self.is_prereqs_scanning = false;
                self.game_prereqs = items;
            }
            WorkerEvent::PrereqInstalled { item, message, next } => {
                if let Some(item) = item {
                    match self.game_prereqs.iter_mut().find(|p| p.id == item.id) {
                        Some(slot) => *slot = *item,
                        None => self.game_prereqs.push(*item),
                    }
                }
                self.set_status(message);
                self.prereq_install_in_flight = next;
            }
            WorkerEvent::DiskTrimCompleted(res) => {
                self.disk_trim_inflight = false;
                match res {
                    Ok(msg) => self.set_status(msg),
                    Err(e) => self.set_status(format!("TRIM failed: {e}")),
                }
                self.scan_disk_health_async();
            }
            WorkerEvent::DriverScanCompleted(updates) => {
                self.driver_updates = updates;
                self.is_driver_scanning = false;
            }
            WorkerEvent::DriverItemUpdated { item, message } => {
                if self.driver_install_in_flight.as_deref() == Some(item.id.as_str()) {
                    self.driver_install_in_flight = None;
                }
                match self.driver_updates.iter_mut().find(|d| d.id == item.id) {
                    Some(slot) => *slot = item,
                    None => self.driver_updates.push(item),
                }
                self.set_status(message);
            }
            WorkerEvent::AutoTuneCompleted(res) => {
                self.is_running_automation = false;
                match res {
                    Ok(result) => {
                        self.set_status_spec(StatusMessageSpec::Raw(format!(
                            "Auto-Tune completed: {} applied, {} failed ({} ms)",
                            result.tweaks_applied, result.tweaks_failed, result.duration_ms
                        )));
                        self.auto_tune_result = Some(result);
                        self.refresh_ledger();
                        self.refresh_system_health();
                        self.force_scan();
                        self.assess_system_health();
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::Raw(format!(
                            "Auto-Tune failed: {}",
                            e
                        )));
                    }
                }
            }
            WorkerEvent::StartupBatchToggled(res) => {
                self.startup_mutating = false;
                // v1.7.0 fix: the batch path incremented startup_tasks_inflight but never released
                // it, leaving the Startup view (and the HUD) busy forever after any batch toggle.
                self.startup_tasks_inflight = self.startup_tasks_inflight.saturating_sub(1);
                self.sync_startup_tasks_busy();
                match res {
                    Ok((count, enable)) => {
                        self.selected_startup_entries.clear();
                        self.refresh_ledger();
                        self.set_status_spec(StatusMessageSpec::Raw(format!(
                            "Batch updated {} startup items (enabled: {})",
                            count, enable
                        )));
                        self.scan_startup_and_tasks_async();
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::Raw(format!(
                            "Batch startup update failed: {}",
                            e
                        )));
                    }
                }
            }
            WorkerEvent::TasksBatchToggled(res) => {
                self.startup_mutating = false;
                self.startup_tasks_inflight = self.startup_tasks_inflight.saturating_sub(1);
                self.sync_startup_tasks_busy();
                match res {
                    Ok((count, enable)) => {
                        self.selected_scheduled_tasks.clear();
                        self.refresh_ledger();
                        self.set_status_spec(StatusMessageSpec::Raw(format!(
                            "Batch updated {} scheduled tasks (enabled: {})",
                            count, enable
                        )));
                        self.scan_startup_and_tasks_async();
                    }
                    Err(e) => {
                        self.set_status_spec(StatusMessageSpec::Raw(format!(
                            "Batch task update failed: {}",
                            e
                        )));
                    }
                }
            }
        }
    }

    fn record_current_baseline(&mut self, label: &str) {
        if let Ok(l) = StateLedger::new(&self.ledger_path) {
            // A baseline needs real process and thread counts, never a placeholder.
            if let Some(m) = self.realtime_metrics.as_ref().filter(|m| {
                m.measured_process_count().is_some() && m.measured_thread_count().is_some()
            }) {
                let opt_count = self
                    .scan_results
                    .iter()
                    .filter(|r| r.current_state == TweakState::AlreadyOptimized)
                    .count();
                let _ = l.save_baseline(
                    m.total_ram_mb,
                    m.used_ram_mb,
                    m.process_count,
                    m.thread_count,
                    m.timer_resolution_ns,
                    opt_count,
                    label,
                );
                self.latest_baseline = l.get_latest_baseline().ok().flatten();
            }
        }
    }

    /// Calculate before and after system impact metrics.
    pub fn calculate_before_after_impact(&self) -> Option<BeforeAfterImpact> {
        let baseline = self.initial_baseline.as_ref()?;
        let current_ram = self
            .realtime_metrics
            .as_ref()
            .map(|m| m.used_ram_mb)
            .unwrap_or(baseline.used_ram_mb);
        let current_processes = self
            .realtime_metrics
            .as_ref()
            .and_then(|m| m.measured_process_count())
            .unwrap_or(baseline.process_count);
        let current_timer = self
            .realtime_metrics
            .as_ref()
            .map(|m| m.timer_resolution_ns)
            .unwrap_or(baseline.timer_resolution_ns);
        let current_opt = self
            .scan_results
            .iter()
            .filter(|r| r.current_state == TweakState::AlreadyOptimized)
            .count();

        let ram_saved = (baseline.used_ram_mb as i64) - (current_ram as i64);
        let processes_saved = (baseline.process_count as i64) - (current_processes as i64);
        let tweaks_gained = current_opt.saturating_sub(baseline.optimized_count);

        Some(BeforeAfterImpact {
            baseline_ram_mb: baseline.used_ram_mb,
            current_ram_mb: current_ram,
            ram_saved_mb: ram_saved,
            baseline_processes: baseline.process_count,
            current_processes,
            processes_saved,
            baseline_timer_ns: baseline.timer_resolution_ns,
            current_timer_ns: current_timer,
            baseline_optimized_count: baseline.optimized_count,
            current_optimized_count: current_opt,
            tweaks_gained,
        })
    }

    /// Active theme palette for all UI view rendering.
    pub fn palette(&self) -> &ThemePalette {
        &self.theme_palette
    }

    /// Retrieve localized text string without allocation.
    pub fn tr(&self, key: TextKey) -> &'static str {
        I18n::get(self.language, key)
    }

    /// Localized keyed string (v1.7.2 catalog) with `{0}`… placeholders filled.
    pub fn tr_x(&self, key: &str, args: &[&str]) -> String {
        crate::core::extra_i18n::trf(self.language, key, args)
    }

    /// Retrieve localized view-specific text string without allocation.
    pub fn tr_v(&self, key: crate::core::view_i18n::ViewTextKey) -> &'static str {
        crate::core::view_i18n::tr_view(self.language, key)
    }

    /// Set typed status message specification and re-render localized string.
    pub fn set_status_spec(&mut self, spec: StatusMessageSpec) {
        self.status_message = status_i18n::localize_status(self.language, &spec);
        self.status_spec = spec;
    }

    /// Set status message from a raw string or format macro.
    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.set_status_spec(StatusMessageSpec::Raw(msg.into()));
    }

    /// Retrieve localized tweak title.
    pub fn tweak_title<'a>(&self, id: &str, fallback: &'a str) -> &'a str {
        crate::core::tweak_i18n::localize_tweak(self.language, id)
            .map(|lt| lt.title)
            .or_else(|| crate::core::wintune_i18n::ledger_title(fallback, self.language))
            .unwrap_or(fallback)
    }

    /// Retrieve localized tweak description.
    pub fn tweak_description<'a>(&self, id: &str, fallback: &'a str) -> &'a str {
        crate::core::tweak_i18n::localize_tweak(self.language, id)
            .map(|lt| lt.description)
            .unwrap_or(fallback)
    }

    /// Retrieve localized category label.
    pub fn tweak_category<'a>(&self, raw_cat: &'a str) -> &'a str {
        crate::core::tweak_i18n::localize_category(self.language, raw_cat)
    }

    /// Retrieve localized sub-category label.
    pub fn tweak_sub_category<'a>(&self, raw_sub: &'a str) -> &'a str {
        crate::core::tweak_i18n::localize_sub_category(self.language, raw_sub)
    }

    /// Retrieve localized broken features list.
    pub fn tweak_broken_features(&self, id: &str, fallback: &[String]) -> Vec<String> {
        if let Some(lt) = crate::core::tweak_i18n::localize_tweak(self.language, id) {
            lt.broken_features.iter().map(|s| s.to_string()).collect()
        } else {
            fallback.to_vec()
        }
    }

    /// Retrieve localized scan detail string.
    pub fn scan_detail_text(&self, sr: &ScanResult) -> String {
        status_i18n::localize_scan_detail(self.language, sr.detail_kind.as_ref(), &sr.status_detail)
    }

    /// Set UI interface language.
    pub fn set_language(&mut self, lang: Language) {
        self.language = lang;
        self.set_status_spec(StatusMessageSpec::LanguageChanged(lang));
    }

    /// Toggle between Dark Mode and Light Mode.
    pub fn toggle_theme_mode(&mut self) {
        let new_mode = match self.theme_mode {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        };
        self.set_theme_mode(new_mode);
    }

    /// Set theme mode (Dark or Light) and immediately rebuild theme palette.
    pub fn set_theme_mode(&mut self, mode: ThemeMode) {
        self.theme_mode = mode;
        self.signature_theme = None;
        self.rebuild_palette();
    }

    /// Choose a signature look (`None` returns to the classic scheme, style and mode).
    pub fn set_signature_theme(&mut self, sig: Option<crate::core::theme::SignatureTheme>) {
        self.signature_theme = sig;
        self.rebuild_palette();
    }

    fn rebuild_palette(&mut self) {
        self.theme_palette =
            ThemePalette::build(self.signature_theme, self.theme_mode, self.color_scheme, self.theme_style);
    }

    /// Set brand accent color scheme.
    pub fn set_color_scheme(&mut self, scheme: ColorScheme) {
        self.color_scheme = scheme;
        self.signature_theme = None;
        self.rebuild_palette();
    }

    /// Set complete UI theme layout & geometry style (Minimalistic, Classic, Glassy, Compact, Materialistic).
    pub fn set_theme_style(&mut self, style: crate::core::theme::UiThemeStyle) {
        self.theme_style = style;
        self.signature_theme = None;
        self.rebuild_palette();
    }

    /// Toggle compact navigation drawer open/closed.
    pub fn toggle_sidebar(&mut self) {
        self.sidebar_open = !self.sidebar_open;
    }

    /// Read active telemetry update interval in milliseconds.
    pub fn telemetry_interval_ms(&self) -> u64 {
        self.telemetry_interval_ms
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Update telemetry interval in milliseconds (clamped to 250..10000 ms).
    pub fn set_telemetry_interval_ms(&mut self, ms: u64) {
        self.telemetry_interval_ms
            .store(ms.clamp(250, 10000), std::sync::atomic::Ordering::Relaxed);
    }

    /// Read active telemetry update interval in fractional seconds.
    pub fn telemetry_interval_secs(&self) -> f32 {
        self.telemetry_interval_ms() as f32 / 1000.0
    }

    /// Navigate to a view tab and close compact drawer, syncing mode & lazily warming view-specific scans.
    pub fn navigate(&mut self, view: ActiveView) {
        // The FPS page was merged into Gaming (its figures were invented, C9 / E1).
        let view = if view == ActiveView::FpsBenchmark { ActiveView::GamingStats } else { view };
        self.record_user_interaction();
        self.sync_search_state();
        self.drop_wintune_questions();
        self.active_view = view;
        self.sidebar_open = false;
        match view {
            ActiveView::EasyDashboard => self.mode = AppMode::Easy,
            ActiveView::AdvancedMatrix => self.mode = AppMode::Advanced,
            // Always fresh: other pages and Windows itself change the same values.
            ActiveView::WinTune => self.scan_wintune_async(),
            ActiveView::CleanAndApps => {
                if self.clean_targets.is_empty() && !self.clean_scan_inflight {
                    self.scan_clean_targets_async();
                }
                if self.installed_appx.is_empty() && !self.appx_scan_inflight {
                    self.scan_appx_and_features_async();
                }
            }
            ActiveView::StartupAndTasks => {
                if self.startup_entries.is_empty()
                    && self.scheduled_tasks.is_empty()
                    && !self.startup_scan_inflight
                {
                    self.scan_startup_and_tasks_async();
                }
            }
            ActiveView::HardwareView if self.power_schemes.is_empty() => {
                self.refresh_platform_inventory();
            }
            ActiveView::DriverBios => {
                if self.bios_info.is_none() && !self.is_bios_scanning {
                    self.scan_bios_info_async();
                }
                if self.driver_updates.is_empty() && !self.is_driver_scanning {
                    self.scan_online_drivers();
                }
            }
            ActiveView::FaultDiagnostics if self.fault_report.is_none() => {
                self.scan_fault_report_async();
            }
            ActiveView::ThermalMonitor => {
                if self.thermal_snapshot.is_none() && !self.is_thermal_scanning {
                    self.scan_thermal_snapshot_async();
                }
            }
            ActiveView::DiskHealth if self.disk_report.is_none() => {
                if !self.is_disk_scanning {
                    self.scan_disk_health_async();
                }
            }
            ActiveView::NetworkDiag if self.dns.now.is_none() => {
                self.network_diag.get_or_insert_with(Default::default);
                self.load_dns_async();
            }
            ActiveView::GamePrerequisites => {
                if self.game_prereqs.is_empty() && !self.is_prereqs_scanning {
                    self.scan_game_prereqs();
                }
            }
            ActiveView::AutomationCenter => {
                if self.system_health_assessment.is_none() {
                    self.refresh_system_health();
                }
                self.refresh_ram_processes();
                if self.ram_facts.is_none() {
                    self.refresh_ram_facts();
                }
            }
            ActiveView::GameOverlay => self.refresh_game_overlay(),
            ActiveView::GameProfiles => self.refresh_game_profiles(),
            ActiveView::GamingStats => self.probe_game_telemetry_async(),
            _ => {}
        }
    }

    /// Navigate to next view in keyboard sequence.
    pub fn nav_next_view(&mut self) {
        let nxt = self.active_view.next();
        self.navigate(nxt);
    }

    /// Navigate to previous view in keyboard sequence.
    pub fn nav_prev_view(&mut self) {
        let prv = self.active_view.prev();
        self.navigate(prv);
    }

    /// Perform online driver scan across Display, Network, Audio, Storage, and Virtual Sandbox devices asynchronously.
    pub fn scan_online_drivers(&mut self) {
        if self.is_driver_scanning {
            return;
        }
        self.is_driver_scanning = true;
        let tx = self.tx_events.clone();
        let waker = self.waker.clone();
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            tx,
            waker,
            |_err| WorkerEvent::DriverScanCompleted(Vec::new()),
            move |tx| {
                let updates = backend.scan_driver_updates();
                let _ = tx.send(WorkerEvent::DriverScanCompleted(updates));
            },
        );
    }

    /// Probe motherboard and BIOS telemetry asynchronously.
    pub fn scan_bios_info_async(&mut self) {
        if self.is_bios_scanning {
            return;
        }
        self.is_bios_scanning = true;
        let tx = self.tx_events.clone();
        let waker = self.waker.clone();
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            tx,
            waker,
            |_err| WorkerEvent::BiosInfoLoaded(crate::hardware::bios::BiosSystemInfo::default()),
            move |tx| {
                let info = backend.probe_bios_info();
                let _ = tx.send(WorkerEvent::BiosInfoLoaded(info));
            },
        );
    }

    /// Scan BSOD minidumps / pending reboot / CBS state on a worker thread via the backend.
    /// (v1.6.1 scanned synchronously in the AppState constructor, on navigation, and from the
    /// view function itself whenever no report existed — i.e. on every rendered frame.)
    pub fn scan_fault_report_async(&mut self) {
        if self.fault_scanning {
            return;
        }
        self.fault_scanning = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |_msg| WorkerEvent::FaultReportLoaded(crate::tools::diagnostics::FaultDiagnosticsReport::default()),
            move |tx| {
                let _ = tx.send(WorkerEvent::FaultReportLoaded(backend.scan_fault_report()));
            },
        );
    }

    /// Run a Fault Diagnostics remediation on a worker thread, then rescan.
    pub fn run_fault_action_async(&mut self, action: crate::tools::diagnostics::FaultAction) {
        if self.fault_action_inflight || self.is_rolling_back {
            return;
        }
        self.fault_action_inflight = true;
        let backend = Arc::clone(&self.backend);
        let report = self.fault_report.clone().unwrap_or_default();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::FaultActionDone(Err(format!("worker panic: {msg}"))),
            move |tx| {
                let _ = tx.send(WorkerEvent::FaultActionDone(backend.fault_remediation(action, &report)));
            },
        );
    }

    /// Ping the DNS catalog and read the active interface on a worker (v1.6.1: UI thread).
    pub fn probe_network_async(&mut self) {
        if self.network_probe_inflight {
            return;
        }
        self.network_probe_inflight = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |_msg| WorkerEvent::NetworkProbed(crate::tools::network_diag::NetworkDiagnostics::default()),
            move |tx| {
                let _ = tx.send(WorkerEvent::NetworkProbed(backend.probe_network()));
            },
        );
    }

    /// Flush the DNS cache on a worker and report the real outcome
    /// (v1.6.1 ignored the result and always claimed success).
    pub fn network_action_async(&mut self, action: crate::tools::network_diag::NetAction) {
        if self.network_action_inflight || self.is_rolling_back {
            return;
        }
        self.network_action_inflight = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::NetworkActionDone(Err(format!("worker panic: {msg}"))),
            move |tx| {
                let _ = tx.send(WorkerEvent::NetworkActionDone(backend.network_action(&action)));
            },
        );
    }

    /// Detect a running game on a worker thread.
    pub fn probe_game_telemetry_async(&mut self) {
        if self.game_probe_inflight {
            return;
        }
        self.game_probe_inflight = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |_msg| WorkerEvent::GameTelemetryProbed(crate::tools::gaming_stats::LiveGameTelemetry::default()),
            move |tx| {
                let _ = tx.send(WorkerEvent::GameTelemetryProbed(backend.probe_game_telemetry()));
            },
        );
    }

    /// Issue ReTrim to all fixed volumes on a worker thread via the backend
    /// (v1.6.1 ran Optimize-Volume synchronously on the UI thread, freezing the window,
    /// and bypassed the backend so it could not be sandboxed).
    pub fn run_trim_all_async(&mut self) {
        if self.disk_trim_inflight || self.is_rolling_back {
            return;
        }
        self.disk_trim_inflight = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::DiskTrimCompleted(Err(format!("TRIM worker panic: {msg}"))),
            move |tx| {
                let res = backend.run_trim_all().map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::DiskTrimCompleted(res));
            },
        );
    }

    /// Probe disk subsystem and SMART telemetry asynchronously.
    pub fn scan_disk_health_async(&mut self) {
        if self.is_disk_scanning {
            return;
        }
        self.is_disk_scanning = true;
        let tx = self.tx_events.clone();
        let waker = self.waker.clone();
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            tx,
            waker,
            |_err| {
                WorkerEvent::DiskReportLoaded(crate::hardware::disks::DiskSubsystemReport::default())
            },
            move |tx| {
                let report = backend.probe_disk_report();
                let _ = tx.send(WorkerEvent::DiskReportLoaded(report));
            },
        );
    }

    /// Probe system thermals and fan speed telemetry asynchronously.
    /// Once after start: what each lever can do here, and whether to offer PawnIO.
    pub fn check_thermal_caps_async(&mut self) {
        let tx = self.tx_events.clone();
        let waker = self.waker.clone();
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            tx,
            waker,
            |_err| WorkerEvent::ThermalCaps(Vec::new(), crate::hardware::pawnio_setup::Offer::Installed),
            move |tx| {
                let p = crate::hardware::profile::HwProfile::get();
                tracing::info!("hardware profile: {}", p.summary());
                let caps = crate::modes::thermal_modes::capabilities(backend.as_ref(), p);
                let offer = if p.form == crate::hardware::profile::FormFactor::VirtualMachine || !p.x86 {
                    // No CPU sensor to reach in a virtual machine or on ARM.
                    crate::hardware::pawnio_setup::Offer::Installed
                } else {
                    crate::hardware::pawnio_setup::offer()
                };
                let _ = tx.send(WorkerEvent::ThermalCaps(caps, offer));
            },
        );
    }

    /// Calibrate this PC's clock caps (user's click; needs a real CPU sensor).
    pub fn start_calibration(&mut self) {
        if self.calibrating || self.thermal_busy {
            return;
        }
        self.calibrating = true;
        self.calibrate_result = None;
        self.calibrate_progress = Some((0, crate::modes::calibrate::steps_for(crate::hardware::profile::HwProfile::get().base_mhz.unwrap_or(0)).len()));
        self.calibrate_cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        let cancel = Arc::clone(&self.calibrate_cancel);
        let tx = self.tx_events.clone();
        let waker = self.waker.clone();
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            tx,
            waker,
            |err| WorkerEvent::CalibrateDone(Err(err)),
            move |tx| {
                let p = crate::hardware::profile::HwProfile::get();
                let progress_tx = tx.clone();
                let res = crate::modes::calibrate::run(
                    backend.as_ref(),
                    p,
                    |i, n| {
                        let _ = progress_tx.send(WorkerEvent::CalibrateProgress(i, n));
                    },
                    &cancel,
                );
                let _ = tx.send(WorkerEvent::CalibrateDone(res));
            },
        );
    }

    /// Install or update PawnIO with the shipped setup (user's click).
    pub fn install_pawnio(&mut self) {
        self.start_pawnio_install(false);
    }

    /// PawnIO missing or older than the shipped one while WinBlast0 runs as administrator:
    /// install it without asking, once per run, unless the user switched the setting off.
    fn maybe_auto_install_pawnio(&mut self) {
        use crate::hardware::pawnio_setup::Offer;
        if crate::hardware::pawnio_setup::should_auto_install(self.pawnio_offer, self.pawnio_auto, self.pawnio_auto_tried)
        {
            self.pawnio_auto_tried = true;
            tracing::info!("PawnIO {}: installing it", if self.pawnio_offer == Offer::Update { "is outdated" } else { "is missing" });
            self.start_pawnio_install(true);
        }
    }

    /// Setting "PawnIO driver": on installs it when missing, off removes it.
    pub fn set_pawnio_auto(&mut self, on: bool) {
        use crate::hardware::pawnio_setup::Offer;
        if self.pawnio_busy || self.pawnio_auto == on {
            return;
        }
        self.pawnio_auto = on;
        if on {
            self.pawnio_dismissed = false;
            if matches!(self.pawnio_offer, Offer::Install | Offer::Update) {
                self.start_pawnio_install(false);
            }
            return;
        }
        if !crate::hardware::pawnio::pawnio_installed() {
            return;
        }
        self.pawnio_busy = true;
        self.pawnio_result = None;
        let tx = self.tx_events.clone();
        let waker = self.waker.clone();
        spawn_guarded_worker(
            tx,
            waker,
            |err| WorkerEvent::PawnioRemoved(Err(err)),
            move |tx| {
                let _ = tx.send(WorkerEvent::PawnioRemoved(crate::hardware::pawnio_setup::uninstall()));
            },
        );
    }

    fn start_pawnio_install(&mut self, auto: bool) {
        if self.pawnio_busy {
            return;
        }
        self.pawnio_job_auto = auto;
        self.pawnio_busy = true;
        self.pawnio_result = None;
        let tx = self.tx_events.clone();
        let waker = self.waker.clone();
        spawn_guarded_worker(
            tx,
            waker,
            |err| WorkerEvent::PawnioDone(Err(err)),
            move |tx| {
                let _ = tx.send(WorkerEvent::PawnioDone(crate::hardware::pawnio_setup::install()));
            },
        );
    }

    /// "Not now" on the PawnIO card (remembered).
    pub fn dismiss_pawnio(&mut self) {
        self.pawnio_dismissed = true;
    }

    pub fn scan_thermal_snapshot_async(&mut self) {
        if self.is_thermal_scanning {
            return;
        }
        self.is_thermal_scanning = true;
        let tx = self.tx_events.clone();
        let waker = self.waker.clone();
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            tx,
            waker,
            |_err| {
                WorkerEvent::ThermalSnapshot(
                    crate::hardware::thermal::SystemThermalSnapshot::default(),
                )
            },
            move |tx| {
                let snap = backend.read_thermal_snapshot();
                let _ = tx.send(WorkerEvent::ThermalSnapshot(snap));
            },
        );
    }

    /// Download, verify and install a driver update on a worker thread via the backend.
    /// (v1.6.1 ran this synchronously on the UI thread and set/cleared the in-flight flag in
    /// the same call, so the window froze and the "Installing" state was never shown.)
    pub fn install_driver_update(&mut self, driver_id: String) {
        if self.driver_install_in_flight.is_some() || self.is_rolling_back {
            return;
        }
        let Some(item) = self.driver_updates.iter().find(|d| d.id == driver_id).cloned() else {
            return;
        };
        self.driver_install_in_flight = Some(driver_id.clone());
        let backend = Arc::clone(&self.backend);
        let staging_dir = std::env::temp_dir().join("winblast_driver_staging");
        let failed_item = item.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::DriverItemUpdated {
                item: failed_item.clone(),
                message: format!("Driver install worker panic: {msg}"),
            },
            move |tx| {
                let mut item = item;
                let message = match backend.install_driver(&mut item, &staging_dir) {
                    Ok(m) => m,
                    Err(e) => format!("Driver install failed: {e}"),
                };
                let _ = tx.send(WorkerEvent::DriverItemUpdated { item, message });
            },
        );
    }

    /// Run the isolated virtual test-driver install (adds the virtual item if needed).
    pub fn test_sandbox_driver_install(&mut self) {
        let id = "virtual_test_sandbox_driver";
        if !self.driver_updates.iter().any(|d| d.id == id) {
            self.driver_updates.push(crate::hardware::driver_update::create_sandbox_test_item());
        }
        self.install_driver_update(id.to_string());
    }

    /// Back up an installed driver package on a worker thread via the backend.
    pub fn backup_driver(&mut self, driver_id: String) {
        if self.driver_install_in_flight.is_some() {
            return;
        }
        let Some(item) = self.driver_updates.iter().find(|d| d.id == driver_id).cloned() else {
            return;
        };
        self.driver_install_in_flight = Some(driver_id);
        let backend = Arc::clone(&self.backend);
        let failed_item = item.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::DriverItemUpdated {
                item: failed_item.clone(),
                message: format!("Driver backup worker panic: {msg}"),
            },
            move |tx| {
                let mut item = item;
                let message = match backend.backup_driver_package(&item) {
                    Ok(path) => format!("Backup created at {}", path.display()),
                    Err(e) => format!("Backup failed: {e}"),
                };
                item.status_message = message.clone();
                let _ = tx.send(WorkerEvent::DriverItemUpdated { item, message });
            },
        );
    }

    /// Launch the performance benchmark on a guarded worker via the backend
    /// (v1.6.1 used an unguarded thread: a panic left the button disabled forever).
    pub fn start_perf_benchmark_async(&mut self) {
        if self.is_benchmarking_perf {
            return;
        }
        self.is_benchmarking_perf = true;
        self.set_status("Running performance benchmark...");
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |_msg| WorkerEvent::PerfBenchmarkCompleted(crate::tools::performance_tests::BenchmarkScore::default()),
            move |tx| {
                let _ = tx.send(WorkerEvent::PerfBenchmarkCompleted(backend.run_perf_benchmark()));
            },
        );
    }

    /// Run one repair routine (or "all" of them sequentially) on a worker thread via the backend.
    /// (v1.6.1 executed SFC/DISM synchronously on the UI thread — minutes of frozen window.)
    pub fn run_repair_task_async(&mut self, id: &str) {
        if self.repair_running.is_some() || self.is_rolling_back {
            return;
        }
        let ids: Vec<String> = if id == "all" {
            self.repair_tasks.iter().map(|t| t.id.to_string()).collect()
        } else if self.repair_tasks.iter().any(|t| t.id == id) {
            vec![id.to_string()]
        } else {
            return;
        };
        self.repair_running = Some(id.to_string());
        let backend = Arc::clone(&self.backend);
        let label = id.to_string();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::RepairStepDone { id: label, result: Err(format!("worker panic: {msg}")), finished: true },
            move |tx| {
                let n = ids.len();
                for (i, tid) in ids.into_iter().enumerate() {
                    let result = backend.run_repair_task(&tid);
                    let _ = tx.send(WorkerEvent::RepairStepDone { id: tid, result, finished: i + 1 == n });
                }
            },
        );
    }

    /// Relaunch WinBlast0 with elevated administrator privileges via Windows UAC.
    pub fn relaunch_elevated(&self) {
        if let Ok(exe) = std::env::current_exe() {
            let clean_exe = crate::core::updater::clean_exe_path(&exe.to_string_lossy());
            let file_w: Vec<u16> = clean_exe.encode_utf16().chain(std::iter::once(0)).collect();
            let op_w: Vec<u16> = "runas".encode_utf16().chain(std::iter::once(0)).collect();
            let hinst = unsafe {
                windows::Win32::UI::Shell::ShellExecuteW(
                    None,
                    windows::core::PCWSTR(op_w.as_ptr()),
                    windows::core::PCWSTR(file_w.as_ptr()),
                    crate::core::background::RESTARTED_ARG_W,
                    None,
                    windows::Win32::UI::WindowsAndMessaging::SW_SHOW,
                )
            };
            if (hinst.0 as isize) > 32 {
                std::process::exit(0);
            } else {
                tracing::warn!(
                    "UAC elevation relaunch was canceled or failed (code: {})",
                    hinst.0 as isize
                );
            }
        }
    }

    /// Check whether current process has Administrator elevation.
    pub fn is_admin_elevated(&self) -> bool {
        self.is_elevated
    }

    /// 2.0 two processes (test switch): apply, undo and reset go through the elevated agent
    /// because this window runs without administrator rights. Off = today's single process.
    pub fn via_agent(&self) -> bool {
        self.agent_window && !self.is_elevated
    }

    /// Relaunch WinBlast0 with administrator privileges.
    pub fn relaunch_as_admin(&mut self) {
        if let Err(e) = crate::core::elevation::relaunch_as_admin() {
            self.set_status_spec(StatusMessageSpec::Raw(format!("Relaunch failed: {e}")));
        }
    }

    /// Trigger asynchronous GitHub release query.
    pub fn check_for_updates(&mut self) {
        self.update_status = UpdateStatus::Checking;
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::UpdateCheckCompleted(Err(format!("Update check stopped: {msg}"))),
            move |tx| {
                let _ = tx.send(WorkerEvent::UpdateCheckCompleted(crate::core::updater::check_latest_release()));
            },
        );
    }

    /// Download latest release binary from GitHub.
    pub fn download_and_install_update(&mut self) {
        let release = match &self.update_status {
            UpdateStatus::Available(info) => info.clone(),
            _ => return,
        };
        self.update_status = UpdateStatus::Downloading { progress_pct: 10.0 };
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::UpdateDownloadCompleted(Err(format!("Download stopped: {msg}"))),
            move |tx| {
                let res = crate::core::updater::download_release(&release);
                let _ = tx.send(WorkerEvent::UpdateDownloadCompleted(res));
            },
        );
    }

    /// Replace binary and restart into new version.
    pub fn apply_and_restart(&mut self) {
        let path = match &self.update_status {
            UpdateStatus::ReadyToRestart { new_binary_path } => new_binary_path.clone(),
            _ => return,
        };
        if let Err(e) = crate::core::updater::apply_and_restart(&path) {
            self.update_status = UpdateStatus::Failed(format!("Restart failed: {e}"));
        }
    }

    /// What a bug report needs to know about this PC and this WinBlast0. Only facts already read;
    /// nothing is measured or looked up for it, and no names or serial numbers are in it.
    pub fn diagnostic_facts(&self) -> String {
        let or_none = |v: Option<String>| v.unwrap_or_else(|| "not read".to_string());
        let exe = std::env::current_exe().ok();
        let lines = [
            ("WinBlast0", env!("CARGO_PKG_VERSION").to_string()),
            ("Program file", or_none(exe.as_ref().map(|p| p.display().to_string()))),
            (
                "Only administrators can change it",
                or_none(exe.as_ref().map(|p| crate::core::trust::is_protected_program(p).to_string())),
            ),
            ("Administrator", self.is_elevated.to_string()),
            (
                "Windows",
                or_none(self.os_info.as_ref().map(|o| format!("{} {} build {}", o.edition, o.display_version, o.build_number))),
            ),
            (
                "Processor",
                or_none(self.cpu_info.as_ref().map(|c| format!("{} ({} cores, {} threads)", c.model_name, c.physical_cores, c.logical_cores))),
            ),
            ("Graphics", self.gpus.iter().map(|g| g.name.clone()).collect::<Vec<_>>().join(", ")),
            ("Language", format!("{:?}", self.language)),
            ("Apply mode", format!("{:?}", self.engine_mode)),
            ("Cooling mode", format!("{:?}, automatic: {}", self.thermal_mode, self.thermal_auto)),
            ("Tweaks in the catalog", self.tweaks.len().to_string()),
            ("Changes that can be undone", self.ledger_active_count.to_string()),
            ("Undo history", self.ledger_error.clone().unwrap_or_else(|| "open".to_string())),
            ("PawnIO", crate::hardware::pawnio_setup::installed_version().unwrap_or_else(|| "not installed".to_string())),
        ];
        lines.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n")
    }

    /// Open GitHub new issue URL in default browser for bug reports.
    pub fn open_bug_report(&self) {
        let _ = crate::core::process::open_url_unelevated(
            "https://github.com/Konstrukturmx/WinBlast-Optimizer/issues/new",
        );
    }

    /// Toggle bottom changelog and transaction ledger drawer.
    pub fn toggle_changelog(&mut self) {
        self.show_changelog = !self.show_changelog;
    }

    /// Clear transaction history ledger.
    pub fn clear_changelog(&mut self) {
        let cleared = StateLedger::new(&self.ledger_path).and_then(|l| l.clear_history());
        match cleared {
            Ok(()) => self.set_status_spec(StatusMessageSpec::ChangelogCleared),
            Err(e) => self.set_status(e.to_string()),
        }
        self.refresh_ledger();
    }

    /// Calculate system-wide optimization progress percentage (0.0 ..= 1.0) over applicable tweaks only.
    pub fn optimization_progress(&self) -> f32 {
        let applicable_count = self
            .scan_results
            .iter()
            .filter(|r| r.current_state != TweakState::NotApplicable)
            .count();
        if applicable_count == 0 {
            return 0.0;
        }
        let opt = self
            .scan_results
            .iter()
            .filter(|r| r.current_state == TweakState::AlreadyOptimized)
            .count() as f32;
        (opt / applicable_count as f32).clamp(0.0, 1.0)
    }

    /// Refresh CPU core parking statuses asynchronously.
    pub fn refresh_core_parking(&mut self) {
        if self.core_parking_inflight || self.is_rolling_back {
            return;
        }
        self.core_parking_inflight = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::CoreParkingRefreshFailed(format!("Core parking refresh panic: {}", msg)),
            move |tx| {
                let state = backend.detect_core_parking_sampled();
                let _ = tx.send(WorkerEvent::CoreParkingUpdated(state));
            },
        );
    }

    /// Unpark all CPU logical cores (100% min/max on the active plan) and record the exact
    /// previous thresholds (with the plan GUID) in the change ledger.
    pub fn unpark_all_cores(&mut self) {
        self.start_parking_action(ParkingAction::UnparkAll);
    }

    /// Let Windows park idle cores again (Windows' default thresholds) and record the change.
    pub fn restore_stock_parking(&mut self) {
        self.start_parking_action(ParkingAction::RestoreStock);
    }

    /// Run a core parking action. A click that lands while a background refresh is running is
    /// queued and started when the refresh finishes, instead of being silently dropped.
    pub fn start_parking_action(&mut self, action: ParkingAction) {
        if self.is_rolling_back || self.core_parking_action_inflight {
            if self.pending_parking_action.take().is_some() {
                // A queued click could not run: don't leave "Unparking…" on screen.
                self.set_status_spec(StatusMessageSpec::Raw(self.tr_x("ThermalBusy", &[])));
            }
            return;
        }
        self.set_status_spec(match action {
            ParkingAction::UnparkAll => StatusMessageSpec::CoreParkingUnparking,
            ParkingAction::RestoreStock => StatusMessageSpec::CoreParkingRestoring,
        });
        if self.core_parking_inflight {
            self.pending_parking_action = Some(action);
            return;
        }
        self.pending_parking_action = None;
        self.core_parking_inflight = true;
        self.core_parking_action_inflight = true;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let restoring = action == ParkingAction::RestoreStock;
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::CoreParkingActionCompleted {
                state: None,
                msg: Err(if restoring {
                    format!("Failed to restore core parking (worker panic): {}", msg)
                } else {
                    format!("Failed to unpark cores (worker panic): {}", msg)
                }),
            },
            move |tx| {
                let result = run_parking_action(backend.as_ref(), &ledger_path, action);
                let state = result.as_ref().ok().map(|_| backend.detect_core_parking_sampled());
                let _ = tx.send(WorkerEvent::CoreParkingActionCompleted { state, msg: result });
            },
        );
    }

    /// User picked a thermal mode: switches automatic mode off and applies it.
    pub fn select_thermal_mode(&mut self, mode: crate::modes::thermal_modes::ThermalMode) {
        self.thermal_auto = false;
        self.thermal_guard.reset();
        if self.start_thermal_mode(mode, true) {
            self.thermal_pending = None;
        } else {
            // Runs as soon as the change in progress is done; a later click replaces it.
            self.thermal_pending = Some(mode);
            self.set_status_spec(StatusMessageSpec::Raw(self.tr_x("ThermalQueued", &[])));
        }
    }

    fn run_pending_thermal_mode(&mut self) {
        if let Some(mode) = self.thermal_pending {
            if self.start_thermal_mode(mode, true) {
                self.thermal_pending = None;
            }
        }
    }

    /// Turn automatic thermal mode switching on or off. The first reading applies at once.
    pub fn set_thermal_auto(&mut self, on: bool) {
        self.thermal_auto = on;
        self.thermal_governor = Default::default();
        self.thermal_clock_watch = Default::default();
        self.thermal_guard.reset();
        self.thermal_auto_input = None;
        self.thermal_last_eval = std::time::Instant::now();
        if on {
            self.thermal_pending = None;
        }
    }

    pub fn set_thermal_auto_ceiling(&mut self, mode: crate::modes::thermal_modes::ThermalMode) {
        self.thermal_auto_ceiling = mode;
    }

    /// Restore every setting a thermal mode changed, then switch reverted tweaks back on.
    pub fn restore_thermal_originals(&mut self) {
        self.select_thermal_mode(crate::modes::thermal_modes::ThermalMode::Default);
    }

    /// Returns false (and changes nothing) while another change is running.
    fn start_thermal_mode(&mut self, mode: crate::modes::thermal_modes::ThermalMode, manual: bool) -> bool {
        if self.thermal_busy || self.is_rolling_back || self.is_applying {
            return false;
        }
        self.thermal_busy = true;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let tweaks = Arc::clone(&self.tweaks);
        let applied: Vec<String> = if manual {
            self.scan_results
                .iter()
                .filter(|r| r.current_state == TweakState::AlreadyOptimized)
                .map(|r| r.tweak_id.clone())
                .collect()
        } else {
            Vec::new()
        };
        let reverted_before = if manual { self.thermal_reverted_tweaks.clone() } else { Vec::new() };
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::ThermalModeApplied {
                mode,
                manual,
                outcome: ThermalOutcome {
                    steps: vec![crate::modes::thermal_modes::Step {
                        what: "All".into(),
                        status: crate::modes::thermal_modes::StepStatus::Failed(msg),
                    }],
                    ..Default::default()
                },
            },
            move |tx| {
                let outcome = run_thermal_mode(
                    backend.as_ref(),
                    &ledger_path,
                    &tweaks,
                    mode,
                    manual,
                    &applied,
                    &reverted_before,
                );
                let _ = tx.send(WorkerEvent::ThermalModeApplied { mode, manual, outcome });
            },
        );
        true
    }

    /// After an Undo from Backup & Undo: if no thermal-mode change is still recorded, every
    /// setting is back to the user's own, so the mode is Balanced and nothing is re-applied.
    fn sync_thermal_mode_with_ledger(&mut self) {
        let open = StateLedger::new(&self.ledger_path)
            .and_then(|l| l.get_history())
            .map(|h| h.iter().any(|e| e.tweak_id == crate::modes::thermal_modes::LEDGER_ID && !e.rolled_back));
        if let Ok(false) = open {
            use crate::modes::thermal_modes::ThermalMode;
            self.thermal_mode = ThermalMode::Default;
            self.thermal_auto = false;
            self.thermal_reapply_pending = false;
            // Tweaks the mode had switched off come back now, not with some later mode.
            if !self.thermal_reverted_tweaks.is_empty() && self.thermal_pending.is_none() {
                self.thermal_pending = Some(ThermalMode::Default);
            }
        }
    }

    /// Once after launch: the levers of the mode that was active last time.
    fn reapply_thermal_mode_once(&mut self) {
        if self.thermal_reapply_pending && !self.thermal_busy && !self.is_rolling_back && !self.is_applying {
            let mode = self.thermal_mode;
            if self.start_thermal_mode(mode, false) {
                self.thermal_reapply_pending = false;
            }
        }
    }

    /// Latest CPU temperature from the readings that also run in the tray (`None` = not read).
    pub fn live_cpu_temp(&self) -> Option<f32> {
        if !self.thermal_auto_flag.load(std::sync::atomic::Ordering::Relaxed) {
            return None; // nothing samples now, an old value would be shown forever
        }
        if self.thermal_auto {
            match self.thermal_auto_input {
                Some(crate::modes::thermal_modes::AutoInput::Temperature { cpu_c, .. }) => Some(cpu_c),
                _ => None,
            }
        } else {
            self.thermal_guard_temp
        }
    }

    /// Time since automatic mode last started a switch (clock peaks are measured anew from then).
    pub fn thermal_since_switch(&self) -> std::time::Duration {
        self.thermal_last_switch.elapsed()
    }

    /// Automatic mode: one reading, and a switch when it asks for one.
    fn on_thermal_auto_sample(
        &mut self,
        cpu: f32,
        temp: Option<f32>,
        gpu: Option<f32>,
        clocks: &crate::hardware::clocks::Clocks,
    ) {
        use crate::modes::thermal_modes::{system_load, trusted_cpu_temp, AutoInput};
        if !self.thermal_auto {
            self.thermal_auto_clocks = None;
            self.on_heat_guard_sample(temp);
            return;
        }
        // Clocks count as load, and a clock held back while busy steps cooler (see `ClockWatch`).
        let clock_dt = self.thermal_last_eval.elapsed().as_secs_f32();
        let verdict = self.thermal_clock_watch.push(clocks, cpu, gpu, clock_dt);
        self.thermal_auto_clocks = Some((clocks.clone(), verdict));
        let load_pct = self.thermal_governor.push_load(system_load(cpu, gpu).max(verdict.load_pct));
        let input = match temp.and_then(trusted_cpu_temp) {
            Some(cpu_c) => AutoInput::Temperature { cpu_c, load_pct },
            None => AutoInput::Load { load_pct },
        };
        self.thermal_auto_input = Some(input);
        if self.thermal_busy || self.is_rolling_back || self.is_applying {
            // Time nobody evaluated must not count as time a wanted mode was held.
            self.thermal_last_eval = std::time::Instant::now();
            return;
        }
        let elapsed = self.thermal_last_eval.elapsed().as_secs_f32();
        self.thermal_last_eval = std::time::Instant::now();
        let since = self.thermal_last_switch.elapsed().as_secs_f32();
        let wanted = self.thermal_governor.evaluate_with(
            self.thermal_mode,
            input,
            self.thermal_auto_ceiling,
            since,
            elapsed,
            verdict.throttled(),
        );
        if let Some(m) = wanted {
            // Only a switch that actually starts counts as one.
            if self.start_thermal_mode(m, false) {
                self.thermal_last_switch = std::time::Instant::now();
                // The new mode sets other clock limits on purpose: measure peaks anew.
                self.thermal_clock_watch.reset();
            }
        }
    }

    /// Manual modes: step cooler while the CPU is too hot, back to the user's mode once it cooled.
    fn on_heat_guard_sample(&mut self, temp: Option<f32>) {
        self.thermal_guard_temp = temp.and_then(crate::modes::thermal_modes::trusted_cpu_temp);
        if self.thermal_busy || self.is_rolling_back || self.is_applying || self.thermal_pending.is_some() {
            self.thermal_last_eval = std::time::Instant::now();
            return;
        }
        let elapsed = self.thermal_last_eval.elapsed().as_secs_f32();
        self.thermal_last_eval = std::time::Instant::now();
        let since = self.thermal_last_switch.elapsed().as_secs_f32();
        // A switch that does not start is simply asked for again by a later reading.
        if let Some(m) = self.thermal_guard.evaluate(self.thermal_mode, temp, elapsed, since) {
            if self.start_thermal_mode(m, false) {
                self.thermal_last_switch = std::time::Instant::now();
                let t = format!("{:.0}", self.thermal_guard_temp.unwrap_or_default());
                let name = self.tr_x(&format!("ThermalMode{}", m.key()), &[]);
                let key = if m < self.thermal_mode { "ThermalGuardCooling" } else { "ThermalGuardBack" };
                self.set_status_spec(StatusMessageSpec::Raw(self.tr_x(key, &[&t, &name])));
            }
        }
    }

    /// Start the parking action queued while a refresh was in flight, if any.
    fn run_pending_parking_action(&mut self) {
        if let Some(action) = self.pending_parking_action.take() {
            self.start_parking_action(action);
        }
    }

    /// Start a full system and network latency benchmark asynchronously.
    pub fn start_latency_benchmark(&mut self) {
        if self.is_benchmarking_latency {
            return;
        }
        self.is_benchmarking_latency = true;
        self.set_status_spec(StatusMessageSpec::LatencyBenchmarkRunning);
        let backend = Arc::clone(&self.backend);
        let stage = if self.latency_before.is_some() {
            "AFTER"
        } else {
            "BEFORE"
        };
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            WorkerEvent::LatencyBenchmarkFailed,
            move |tx| {
                let bench = backend.run_latency_benchmark(stage);
                let _ = tx.send(WorkerEvent::LatencyBenchmarkCompleted(bench));
            },
        );
    }

    /// Set current latency test snapshot as "Before" baseline.
    pub fn set_latency_baseline_before(&mut self) {
        if let Some(bench) = &self.latest_latency_bench {
            let mut before = bench.clone();
            before.stage = "BEFORE".to_string();
            self.latency_before = Some(before);
            self.latency_after = None;
            self.set_status_spec(StatusMessageSpec::LatencyBaselineSaved);
        } else {
            self.set_status_spec(StatusMessageSpec::LatencyRunTestFirst);
        }
    }

    /// Trigger a full non-blocking background system scan (ignores if one is already running).
    pub fn start_scan(&mut self) {
        if self.scan_worker_inflight {
            return;
        }
        self.run_scan_internal();
    }

    /// Force a fresh system scan, bumping the epoch so any older in-flight scan is discarded.
    pub fn force_scan(&mut self) {
        self.run_scan_internal();
    }

    fn run_scan_internal(&mut self) {
        self.is_scanning = true;
        self.scan_worker_inflight = true;
        self.mutated_during_scan.clear();
        self.progress = 0.25;
        self.progress_message = Some(self.tr(TextKey::ProgressBarScanning).to_string());
        self.current_epoch += 1;
        let epoch = self.current_epoch;
        self.set_status_spec(StatusMessageSpec::ScanningStart);

        let backend = Arc::clone(&self.backend);
        let tweaks = Arc::clone(&self.tweaks);
        let build = self
            .os_info
            .as_ref()
            .map(|o| o.build_number)
            .unwrap_or(19041);
        let edition = self
            .os_info
            .as_ref()
            .map(|o| o.edition.clone())
            .unwrap_or_else(|| "Pro".to_string());

        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::ScanFailed { epoch, error: msg },
            move |tx| {
                let results = scan_all_tweaks_parallel_with(&*backend, &tweaks, build, &edition);
                let _ = tx.send(WorkerEvent::ScanCompleted { epoch, results });
            },
        );
    }

    /// Toggle between Normal (staged batch apply) and Instant (immediate apply/revert) mode.
    pub fn toggle_engine_mode(&mut self) {
        self.engine_mode = match self.engine_mode {
            EngineMode::Normal => {
                self.staged_transitions.clear();
                self.selected_tweaks.clear();
                self.pending_actions.clear();
                self.pending_items.clear();
                EngineMode::Instant
            }
            EngineMode::Instant => {
                for id in &self.selected_tweaks {
                    self.staged_transitions
                        .entry(id.clone())
                        .or_insert(StagedTransition::StageApply);
                }
                self.refresh_pending_actions();
                EngineMode::Normal
            }
        };
        self.set_status_spec(match self.engine_mode {
            EngineMode::Instant => StatusMessageSpec::ModeSwitchedInstant,
            EngineMode::Normal => StatusMessageSpec::ModeSwitchedNormal,
        });
    }

    /// Determine whether a tweak's switch should be rendered as Active/ON (O(1) via scan_index).
    pub fn is_switch_active(&self, tweak_id: &str) -> bool {
        if self.engine_mode == EngineMode::Instant {
            return self
                .get_tweak_scan(tweak_id)
                .map(|r| r.current_state == TweakState::AlreadyOptimized)
                .unwrap_or(false);
        }
        if let Some(transition) = self.staged_transitions.get(tweak_id) {
            match transition {
                StagedTransition::StageApply => true,
                StagedTransition::StageRevert => false,
            }
        } else {
            self.get_tweak_scan(tweak_id)
                .map(|r| r.current_state == TweakState::AlreadyOptimized)
                .unwrap_or(false)
        }
    }

    /// Instant Mode leaves this tweak alone, because it would need a restart or a sign-out.
    pub fn instant_skips(&self, tweak_id: &str) -> bool {
        self.engine_mode == EngineMode::Instant
            && !crate::executor::live_effect::takes_effect(tweak_id).is_live()
    }

    /// Label of a tweak that does not work before a restart or sign-out.
    /// "Can be undone" / "Needs the Store to undo" / "Cannot be undone", with its tone.
    pub fn undo_label(&self, tweak_id: &str) -> (String, &'static str) {
        use crate::core::risk::UndoKind;
        let kind = self.tweaks.iter().find(|t| t.id == tweak_id).map_or(UndoKind::NotUndoable, |t| t.undo_kind());
        let (key, tone) = match kind {
            UndoKind::Undoable => ("UndoCan", "muted"),
            UndoKind::NeedsStore => ("UndoNeedsStore", "warning"),
            UndoKind::NotUndoable => ("UndoCannot", "danger"),
        };
        (self.tr_x(key, &[]), tone)
    }

    pub fn restart_label(&self, tweak_id: &str) -> Option<String> {
        let key = if self.restart_pending.contains(tweak_id) {
            Some("WtRestartReboot")
        } else {
            crate::executor::live_effect::label_key(tweak_id)
        };
        key.map(|k| self.tr_x(k, &[]))
    }

    /// Take the tweaks Instant Mode skips out of `ids` and return how many there were.
    fn drop_instant_skips(&self, ids: &mut Vec<String>) -> usize {
        let before = ids.len();
        ids.retain(|id| !self.instant_skips(id));
        before - ids.len()
    }

    /// After a change: restart Explorer if needed (Instant Mode only) and say what is left.
    fn on_live_refreshed(
        &mut self,
        ids: &[String],
        out: crate::executor::live_effect::LiveOutcome,
        skipped: usize,
    ) {
        for id in ids {
            self.restart_pending.remove(id);
        }
        let mut notes = Vec::new();
        if skipped > 0 {
            notes.push(self.tr_x("InstantSkipped", &[&skipped.to_string()]));
        }
        if !out.pending.is_empty() {
            let names: Vec<String> = out
                .pending
                .iter()
                .map(|id| {
                    let title = self.tweaks.iter().find(|t| &t.id == id).map_or(id.as_str(), |t| &t.title);
                    self.tweak_title(id, title).to_string()
                })
                .collect();
            notes.push(self.tr_x("InstantPending", &[&names.join(", ")]));
            self.restart_pending.extend(out.pending);
        }
        if out.explorer && self.engine_mode == EngineMode::Instant {
            notes.push(self.tr_x("InstantExplorer", &[]));
            self.restart_explorer_soon();
        }
        if !notes.is_empty() {
            let note = notes.join(" ");
            // A scan may follow and would replace the line; it shows the note again at its end.
            self.live_note = self.is_scanning.then(|| note.clone());
            self.set_status(note);
        }
    }

    /// Restart Explorer once, two seconds after the last change that needs it.
    fn restart_explorer_soon(&mut self) {
        use std::sync::atomic::Ordering;
        let turn = self.explorer_turn.fetch_add(1, Ordering::SeqCst) + 1;
        let latest = Arc::clone(&self.explorer_turn);
        let backend = Arc::clone(&self.backend);
        let busy = self.tr_x("InstantExplorerBusy", &[]);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::ExplorerRestarted(Err(format!("Explorer restart panic: {msg}"))),
            move |tx| {
                std::thread::sleep(std::time::Duration::from_secs(2));
                if latest.load(Ordering::SeqCst) != turn {
                    return;
                }
                let _ = tx.send(if backend.explorer_is_copying() {
                    WorkerEvent::StatusUpdate(busy)
                } else {
                    WorkerEvent::ExplorerRestarted(
                        backend.restart_explorer_safely().map_err(|e| e.to_string()),
                    )
                });
            },
        );
    }

    /// Handle user interaction with a tweak's toggle switch.
    pub fn handle_switch_click(&mut self, tweak_id: String) {
        if self.is_applying || self.is_rolling_back || self.in_flight_tweaks.contains(&tweak_id) {
            return;
        }

        let is_currently_active = self.is_switch_active(&tweak_id);
        let target_active = !is_currently_active;

        match self.engine_mode {
            EngineMode::Normal => {
                let live_optimized = self
                    .get_tweak_scan(&tweak_id)
                    .map(|r| r.current_state == TweakState::AlreadyOptimized)
                    .unwrap_or(false);

                if target_active == live_optimized {
                    self.staged_transitions.remove(&tweak_id);
                    self.selected_tweaks.remove(&tweak_id);
                } else if target_active {
                    self.staged_transitions
                        .insert(tweak_id.clone(), StagedTransition::StageApply);
                    self.selected_tweaks.insert(tweak_id);
                } else {
                    self.staged_transitions
                        .insert(tweak_id.clone(), StagedTransition::StageRevert);
                    self.selected_tweaks.insert(tweak_id);
                }
                self.refresh_pending_actions();
                self.set_status_spec(StatusMessageSpec::StagedCount(
                    self.staged_transitions.len(),
                ));
            }
            EngineMode::Instant if self.instant_skips(&tweak_id) => {
                let title = self.tweaks.iter().find(|t| t.id == tweak_id).map_or("", |t| &t.title);
                let title = self.tweak_title(&tweak_id, title).to_string();
                let text = self.tr_x("InstantSkipOne", &[&title]);
                self.set_status(text);
            }
            EngineMode::Instant => {
                self.in_flight_tweaks.insert(tweak_id.clone());
                let tweak_def = match self.tweaks.iter().find(|t| t.id == tweak_id).cloned() {
                    Some(t) => t,
                    None => {
                        self.in_flight_tweaks.remove(&tweak_id);
                        return;
                    }
                };

                let backend = Arc::clone(&self.backend);
                let ledger_path = self.ledger_path.clone();
                let epoch = self.current_epoch;
                let lang = self.language;
                let panic_id = tweak_def.id.clone();
                let build = self
                    .os_info
                    .as_ref()
                    .map(|o| o.build_number)
                    .unwrap_or(19041);
                let edition = self
                    .os_info
                    .as_ref()
                    .map(|o| o.edition.clone())
                    .unwrap_or_else(|| "Pro".to_string());

                self.set_status_spec(StatusMessageSpec::InstantUpdating {
                    tweak_id: tweak_def.id.clone(),
                    tweak_title_fallback: tweak_def.title.clone(),
                    apply: target_active,
                });

                spawn_guarded_worker(
                    self.tx_events.clone(),
                    self.waker.clone(),
                    move |msg| WorkerEvent::SingleTweakFailed {
                        epoch,
                        tweak_id: panic_id,
                        error: format!("Worker panic: {}", msg),
                    },
                    move |tx| {
                        let ledger = match StateLedger::new(&ledger_path) {
                            Ok(l) => l,
                            Err(e) => {
                                let _ = tx.send(WorkerEvent::SingleTweakFailed {
                                    epoch,
                                    tweak_id: tweak_def.id.clone(),
                                    error: format!("Ledger error: {}", e),
                                });
                                return;
                            }
                        };

                        let res = if target_active {
                            crate::executor::engine::apply_tweak_with(
                                &tweak_def, &ledger, &*backend,
                            )
                        } else {
                            // Off restores the user's recorded values only (2.0: one meaning
                            // for Off); "Reset to Windows defaults" is a separate action.
                            match crate::executor::engine::undo_tweak_with(
                                &tweak_def.id, &ledger, &*backend,
                            ) {
                                Ok(Some(n)) => Ok(n),
                                Ok(None) => {
                                    let title = crate::core::tweak_i18n::localize_tweak(lang, &tweak_def.id)
                                        .map_or(tweak_def.title.as_str(), |t| t.title);
                                    let _ = tx.send(WorkerEvent::SingleTweakFailed {
                                        epoch,
                                        tweak_id: tweak_def.id.clone(),
                                        error: crate::core::extra_i18n::trf(lang, "OffNoRecord", &[title]),
                                    });
                                    return;
                                }
                                Err(e) => Err(e),
                            }
                        };

                        match res {
                            Ok(_) => {
                                let live =
                                    crate::executor::live_effect::refresh(&[&tweak_def], &*backend);
                                let updated_result =
                                    scan_single_tweak_with(&*backend, &tweak_def, build, &edition);
                                let _ = tx.send(WorkerEvent::SingleTweakUpdated {
                                    epoch,
                                    tweak_id: tweak_def.id.clone(),
                                    result: updated_result,
                                });
                                let _ = tx.send(WorkerEvent::LiveRefreshed {
                                    ids: vec![tweak_def.id.clone()],
                                    outcome: live,
                                    skipped: 0,
                                });
                            }
                            Err(e) => {
                                let _ = tx.send(WorkerEvent::SingleTweakFailed {
                                    epoch,
                                    tweak_id: tweak_def.id.clone(),
                                    error: crate::core::wintune_i18n::error_text(&e, lang),
                                });
                            }
                        }
                    },
                );
            }
        }
    }

    /// Reset performance baseline to the current system metrics asynchronously on a guarded worker.
    pub fn reset_baseline(&mut self) {
        if self.baseline_reset_inflight {
            return;
        }
        self.baseline_reset_inflight = true;
        self.set_status_spec(StatusMessageSpec::BaselineResetting);
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let opt_count = self
            .scan_results
            .iter()
            .filter(|r| r.current_state == TweakState::AlreadyOptimized)
            .count();

        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::BaselineReset(Err(format!("Baseline reset panic: {}", msg))),
            move |tx| {
                let res =
                    (|| -> Result<(Option<SystemBaseline>, Option<SystemBaseline>), String> {
                        let ledger = StateLedger::new(&ledger_path)
                            .map_err(|e| format!("Failed to open ledger: {}", e))?;
                        let snap = backend.capture_latency();
                        if snap.process_count == 0 || snap.measured_thread_count().is_none() {
                            return Err("Windows did not report the process and thread counts; the baseline was not changed".to_string());
                        }
                        ledger
                            .reset_baseline(
                                snap.total_ram_mb,
                                snap.used_ram_mb,
                                snap.process_count,
                                snap.thread_count,
                                snap.timer_resolution_ns,
                                opt_count,
                                "User Reset Baseline",
                            )
                            .map_err(|e| format!("Failed to reset baseline: {}", e))?;
                        let initial = ledger.get_initial_baseline().ok().flatten();
                        let latest = ledger.get_latest_baseline().ok().flatten();
                        Ok((initial, latest))
                    })();
                let _ = tx.send(WorkerEvent::BaselineReset(res));
            },
        );
    }

    /// Apply all staged tweaks with SQLite transactional rollback recording.
    /// Settings Guard: read which tweaks the history says are in effect, off the UI thread; the
    /// comparison with the scan happens when the answer arrives (`GuardActive`).
    pub fn check_guard(&mut self) {
        let path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |_| WorkerEvent::GuardActive(Default::default()),
            move |tx| {
                let active = StateLedger::new(&path).and_then(|l| l.active_tweak_ids()).unwrap_or_else(|e| {
                    tracing::warn!("Settings Guard: undo history unreadable: {e}");
                    Default::default()
                });
                let _ = tx.send(WorkerEvent::GuardActive(active));
            },
        );
    }

    /// Settings Guard "Restore": apply the reset tweaks again as one batch (recorded as usual).
    pub fn guard_restore(&mut self) {
        if self.guard_resets.is_empty() || self.is_applying {
            return;
        }
        self.selected_tweaks.clear();
        self.staged_transitions.clear();
        for id in std::mem::take(&mut self.guard_resets) {
            self.guard_ignored.remove(&id);
            self.selected_tweaks.insert(id);
        }
        self.apply_selected();
    }

    /// Settings Guard "Ignore": leave these settings as Windows set them, until applied again.
    pub fn guard_ignore(&mut self) {
        self.guard_ignored.extend(std::mem::take(&mut self.guard_resets));
    }

    pub fn apply_selected(&mut self) {
        if self.is_applying || self.is_rolling_back || !self.in_flight_tweaks.is_empty() {
            return;
        }
        let mut to_apply = Vec::new();
        let mut to_revert = Vec::new();

        for (id, transition) in &self.staged_transitions {
            match transition {
                StagedTransition::StageApply => to_apply.push(id.clone()),
                StagedTransition::StageRevert => to_revert.push(id.clone()),
            }
        }

        for id in &self.selected_tweaks {
            if !self.staged_transitions.contains_key(id) {
                to_apply.push(id.clone());
            }
        }

        let skipped =
            self.drop_instant_skips(&mut to_apply) + self.drop_instant_skips(&mut to_revert);
        if to_apply.is_empty() && to_revert.is_empty() {
            if skipped > 0 {
                let text = self.tr_x("InstantSkipped", &[&skipped.to_string()]);
                self.set_status(text);
            } else {
                self.set_status_spec(StatusMessageSpec::NothingStaged);
            }
            return;
        }

        self.is_applying = true;
        self.progress = 0.50;
        self.progress_message = Some(self.tr(TextKey::ProgressBarApplying).to_string());
        self.set_status_spec(StatusMessageSpec::BatchApplying {
            apply_count: to_apply.len(),
            revert_count: to_revert.len(),
        });

        let lang = self.language;
        let backend = Arc::clone(&self.backend);
        let tweaks = Arc::clone(&self.tweaks);
        let ledger_path = self.ledger_path.clone();
        let via_agent = self.via_agent();

        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::ApplyCompleted(Err(format!("Apply worker panic: {}", msg))),
            move |tx| {
                let res = (|| -> Result<usize, String> {
                    let mut count = 0usize;
                    let report = if via_agent {
                        // The elevated agent makes the machine changes and records them (same
                        // engine); per-user ones may be made here (`apply_via_agent`).
                        let (n, unrecorded, report) = apply_via_agent(&to_apply, &to_revert, &tweaks, &*backend, lang)?;
                        count += n;
                        if !unrecorded.is_empty() {
                            let _ = tx.send(WorkerEvent::OffUnrecorded(unrecorded));
                        }
                        report
                    } else {
                        let ledger = StateLedger::new(&ledger_path)
                            .map_err(|e| format!("Failed to open ledger: {}", e))?;
                        if !to_revert.is_empty() {
                            // Off puts back the recorded values only (2.0: one meaning for Off).
                            let (n, unrecorded) =
                                crate::executor::engine::undo_tweaks_by_id_with(&to_revert, &ledger, &*backend)
                                    .map_err(|e| crate::core::wintune_i18n::error_text(&e, lang))?;
                            count += n;
                            if !unrecorded.is_empty() {
                                let _ = tx.send(WorkerEvent::OffUnrecorded(unrecorded));
                            }
                        }
                        // Every tweak is tried and read back; one failure no longer stops the rest.
                        (!to_apply.is_empty())
                            .then(|| crate::executor::engine::apply_batch_with(&to_apply, &tweaks, &ledger, &*backend))
                    };
                    if let Some(report) = report {
                        count += report.total_actions();
                        let failed: Vec<String> = report
                            .failed()
                            .iter()
                            .map(|(id, why)| {
                                let fallback = tweaks.iter().find(|t| t.id == *id).map_or(*id, |t| t.title.as_str());
                                let title = crate::core::tweak_i18n::localize_tweak(lang, id).map_or(fallback, |t| t.title);
                                format!("{title}: {why}")
                            })
                            .collect();
                        let _ = tx.send(WorkerEvent::BatchReported(Box::new(report)));
                        if !failed.is_empty() {
                            return Err(failed.join("\n"));
                        }
                    }
                    Ok(count)
                })();
                // Also after an error: part of the batch may be applied, and the values are read back.
                let ids: Vec<String> = to_revert.into_iter().chain(to_apply).collect();
                let changed: Vec<_> = tweaks.iter().filter(|t| ids.contains(&t.id)).collect();
                let outcome = crate::executor::live_effect::refresh(&changed, &*backend);
                let _ = tx.send(WorkerEvent::ApplyCompleted(res));
                let _ = tx.send(WorkerEvent::LiveRefreshed { ids, outcome, skipped });
            },
        );
    }

    /// Solve the current optimization goal using A* heuristic graph search,
    /// validate Pareto dominance with Raven, and sequence dependencies via Dijkstra.
    pub fn solve_current_goal(&mut self) {
        let planner = crate::graph::astar::AStarPlanner::new();
        let candidates: Vec<crate::graph::astar::TweakCandidate> = self
            .tweaks
            .iter()
            .filter(|t| self.may_pick_for_user(t))
            .filter(|t| {
                if let Some(sr) = self.get_tweak_scan(&t.id) {
                    sr.current_state != TweakState::AlreadyOptimized
                        && sr.current_state != TweakState::NotApplicable
                } else {
                    true
                }
            })
            .map(|t| {
                let risk_weight = match t.valuation.stability_risk {
                    crate::core::risk::RiskLevel::Safe => 0,
                    crate::core::risk::RiskLevel::Low => 1,
                    crate::core::risk::RiskLevel::Moderate => 2,
                    crate::core::risk::RiskLevel::High => 4,
                    crate::core::risk::RiskLevel::Extreme => 8,
                };
                let requires_reboot =
                    t.valuation.reversibility == crate::core::risk::Reversibility::RequiresReboot;
                crate::graph::astar::TweakCandidate {
                    id: t.id.clone(),
                    category: t.category.clone(),
                    perf_gain: t.valuation.performance_gain as u32,
                    privacy_gain: t.valuation.privacy_gain as u32,
                    risk_weight,
                    requires_reboot,
                }
            })
            .collect();

        let mut plan = planner.plan(&self.active_goal, &candidates);
        let chosen: std::collections::HashSet<&str> = plan.selected_tweak_ids.iter().map(String::as_str).collect();

        let raven = crate::graph::raven::RavenEngine::default();
        let raven_candidates: Vec<crate::graph::raven::TweakCriteria> = self
            .tweaks
            .iter()
            .filter(|t| chosen.contains(t.id.as_str()))
            .map(|t| {
                let stab_score = match t.valuation.stability_risk {
                    crate::core::risk::RiskLevel::Safe => 0.0,
                    crate::core::risk::RiskLevel::Low => 2.5,
                    crate::core::risk::RiskLevel::Moderate => 5.0,
                    crate::core::risk::RiskLevel::High => 8.5,
                    crate::core::risk::RiskLevel::Extreme => 10.0,
                };
                let rev_score = match t.valuation.reversibility {
                    crate::core::risk::Reversibility::Instant => 10.0,
                    crate::core::risk::Reversibility::RequiresLogoff => 7.0,
                    crate::core::risk::Reversibility::RequiresReboot => 4.0,
                    crate::core::risk::Reversibility::RequiresPackageReinstall => 2.0,
                };
                crate::graph::raven::TweakCriteria {
                    id: t.id.clone(),
                    title: t.title.clone(),
                    performance_gain: t.valuation.performance_gain as f32,
                    privacy_gain: t.valuation.privacy_gain as f32,
                    stability_risk: stab_score,
                    reversibility_score: rev_score,
                    conflicts_with: t.conflicts_with.clone(),
                }
            })
            .collect();

        let (sanitized_ids, resolutions) = raven.resolve_conflicts(&raven_candidates);
        if !resolutions.is_empty() {
            // The plan shown and staged is the one without the tweaks that lost a conflict.
            plan.selected_tweak_ids.retain(|id| sanitized_ids.contains(id));
            let kept = |f: fn(&crate::graph::astar::TweakCandidate) -> u32| -> u32 {
                candidates.iter().filter(|c| plan.selected_tweak_ids.contains(&c.id)).map(f).sum()
            };
            let (perf, privacy) = (kept(|c| c.perf_gain), kept(|c| c.privacy_gain));
            let (risk, reboots) = (kept(|c| c.risk_weight), kept(|c| c.requires_reboot as u32));
            plan.achieved_perf_gain = perf;
            plan.achieved_privacy_gain = privacy;
            plan.total_risk_score = risk;
            plan.reboots_needed = reboots as usize;
            plan.satisfied_goal =
                perf >= self.active_goal.min_perf_gain && privacy >= self.active_goal.min_privacy_gain;
        }
        self.raven_resolutions = resolutions;

        let scheduler = crate::graph::dijkstra::DijkstraScheduler::new();
        let tweak_tuples = self.tweaks.iter().map(|t| {
            let requires_reboot =
                t.valuation.reversibility == crate::core::risk::Reversibility::RequiresReboot;
            let touches_services = t
                .actions
                .iter()
                .any(|a| matches!(a, TweakAction::ServiceState { .. }));
            (
                t.id.as_str(),
                t.prerequisites.as_slice(),
                requires_reboot,
                touches_services,
            )
        });

        let execution_order = scheduler.schedule_execution(tweak_tuples, &sanitized_ids);
        self.scheduled_order = Some(execution_order);
        self.planned_path = Some(plan);
    }

    /// Stage all tweaks recommended by the current A* plan into pending mutations.
    pub fn stage_planned_goal(&mut self) {
        if let Some(plan) = &self.planned_path {
            let count = plan.selected_tweak_ids.len();
            for id in &plan.selected_tweak_ids {
                self.selected_tweaks.insert(id.clone());
                self.staged_transitions
                    .insert(id.clone(), StagedTransition::StageApply);
            }
            self.refresh_pending_actions();
            self.set_status_spec(StatusMessageSpec::Raw(self.tr_x("PlanStaged", &[&count.to_string()])));
        }
    }

    /// Create a Windows System Restore point asynchronously.
    pub fn create_restore_point(&mut self) {
        if self.restore_point_inflight {
            return;
        }
        self.restore_point_inflight = true;
        self.set_status_spec(StatusMessageSpec::RestorePointCreating);
        let backend = Arc::clone(&self.backend);

        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::RestorePointCreated(Err(format!("Restore point panic: {}", msg))),
            move |tx| {
                let res = backend
                    .create_restore_point("WinBlast0 Pre-Optimization Restore Point")
                    .map_err(|e| format!("Restore point error: {}", e));
                let _ = tx.send(WorkerEvent::RestorePointCreated(res));
            },
        );
    }

    /// Reload the list of system restore points.
    pub fn refresh_restore_points(&mut self) {
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::StatusUpdate(format!("Restore point scan panic: {}", msg)),
            move |tx| {
                if let Ok(points) = backend.list_restore_points() {
                    let _ = tx.send(WorkerEvent::RestorePointsLoaded(points));
                }
            },
        );
    }

    /// Roll back an individual ledger mutation by its database ID.
    /// Undo is possible: nothing else is changing settings right now.
    pub fn can_undo(&self) -> bool {
        !self.is_rolling_back && !self.is_applying && !self.thermal_busy && self.in_flight_tweaks.is_empty()
    }

    pub fn rollback_entry(&mut self, entry_id: i64) {
        if !self.can_undo() {
            return;
        }
        self.is_rolling_back = true;
        self.rollback_of_thermal = self
            .ledger_history
            .iter()
            .any(|e| e.id == entry_id && e.tweak_id == crate::modes::thermal_modes::LEDGER_ID);
        self.set_status_spec(StatusMessageSpec::RollingBack(entry_id));
        let lang = self.language;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let via_agent = self.via_agent();

        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::RollbackCompleted(Err(format!("Rollback worker panic: {}", msg))),
            move |tx| {
                let res = (|| -> Result<RollbackRefreshData, String> {
                    let ledger = StateLedger::new(&ledger_path)
                        .map_err(|e| format!("Failed to open ledger: {}", e))?;
                    let history = ledger
                        .get_history()
                        .map_err(|e| format!("Failed to read history: {}", e))?;
                    let entry = history
                        .into_iter()
                        .find(|e| e.id == entry_id)
                        .ok_or_else(|| format!("Entry #{} not found", entry_id))?;
                    if via_agent {
                        let (_, skipped) = crate::agent::client::with_agent(lang, |c| c.undo_changes(&[entry_id]))
                            .map_err(|e| agent_error_text(&e, lang))?;
                        if !skipped.is_empty() {
                            return Err(crate::core::extra_i18n::trf(lang, "AgentErrRefused", &[&format!("#{entry_id}")]));
                        }
                    } else {
                        crate::executor::engine::rollback_entry_with(&entry, &ledger, &*backend)
                            .map_err(|e| crate::core::wintune_i18n::error_text(&e, lang))?;
                    }

                    let raw_action = entry
                        .action_type
                        .strip_prefix("Revert:")
                        .unwrap_or(&entry.action_type);
                    let kind = raw_action.split(':').next().unwrap_or_default();
                    let needs_startup_refresh =
                        matches!(kind, "StartupApproved" | "ServiceState" | "ScheduledTask");
                    let needs_features_refresh = kind == "WindowsFeature";
                    let needs_telemetry_audit = matches!(kind, "HostsBlock" | "ServiceState");
                    let needs_tweak_rescan = !matches!(kind, "GpuMsi" | "StartupApproved");

                    Ok(RollbackRefreshData {
                        gpus: backend.detect_gpus(),
                        hags_enabled: backend.is_hags_enabled(),
                        mpo_disabled: backend.is_mpo_disabled(),
                        core_parking: backend.detect_core_parking_sampled(),
                        power_schemes: backend.list_power_schemes(),
                        hibernation_status: backend.query_hibernation_status(),
                        needs_tweak_rescan,
                        needs_telemetry_audit,
                        needs_startup_refresh,
                        needs_features_refresh,
                    })
                })();
                let _ = tx.send(WorkerEvent::RollbackCompleted(res));
            },
        );
    }

    /// Toggle PCIe MSI mode for a GPU adapter and record in ledger.
    pub fn toggle_gpu_msi(&mut self, pnp_id: String, enable: bool, priority: u32) {
        if self.is_rolling_back || self.gpu_msi_inflight.contains(&pnp_id) {
            return;
        }
        self.gpu_msi_inflight.insert(pnp_id.clone());
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let new_prio = priority.clamp(1, 3);
        let panic_pnp = pnp_id.clone();

        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::GpuMsiUpdated {
                pnp_id: panic_pnp,
                result: Err(format!("MSI worker panic: {}", msg)),
                gpus: None,
            },
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let Some((prev_msi, prev_prio)) = backend
                    .detect_gpus()
                    .into_iter()
                    .find(|g| g.pnp_instance_id == pnp_id)
                    .map(|g| (g.msi_enabled, g.interrupt_priority))
                else {
                    let _ = tx.send(WorkerEvent::GpuMsiUpdated {
                        pnp_id,
                        result: Err(
                            "MSI configuration error: the GPU's current MSI setting could not be read, so nothing was changed"
                                .to_string(),
                        ),
                        gpus: None,
                    });
                    return;
                };
                let res = crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    "gpu_msi_mode",
                    &format!("GpuMsi:{}", pnp_id),
                    &{
                        let irq = format!(
                            r"SYSTEM\CurrentControlSet\Enum\{pnp_id}\Device Parameters\Interrupt Management"
                        );
                        crate::executor::engine::with_exact_priors(
                            &format!("{}|{}", prev_msi, prev_prio),
                            &[
                                ("HKLM", format!(r"{irq}\MessageSignaledInterruptProperties"), "MSISupported"),
                                ("HKLM", format!(r"{irq}\Affinity Policy"), "DevicePriority"),
                            ],
                            None,
                            &*backend,
                        )
                    },
                    &format!("{}|{}", enable, new_prio),
                    || backend.set_gpu_msi_mode(&pnp_id, enable, new_prio),
                )
                    .map_err(|e| format!("MSI configuration error: {}", e));
                let gpus = if res.is_ok() {
                    Some(backend.detect_gpus())
                } else {
                    None
                };
                let _ = tx.send(WorkerEvent::GpuMsiUpdated {
                    pnp_id,
                    result: res,
                    gpus,
                });
            },
        );
    }

    /// Toggle Hardware Accelerated GPU Scheduling asynchronously and log in changelog ledger.
    pub fn toggle_hags(&mut self, enable: bool) {
        if self.hags_inflight || self.is_rolling_back {
            return;
        }
        self.hags_inflight = true;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::HagsUpdated {
                enable,
                result: Err(format!("HAGS worker panic: {}", msg)),
            },
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let prev = backend.is_hags_enabled();
                let res = crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    "gpu_hags",
                    "GpuHags:HwSchMode",
                    &crate::executor::engine::with_exact_priors(
                        if prev { "true" } else { "false" },
                        &[("HKLM", "SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers".into(), "HwSchMode")],
                        None,
                        &*backend,
                    ),
                    if enable { "true" } else { "false" },
                    || backend.set_hags(enable),
                ).map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::HagsUpdated {
                    enable,
                    result: res,
                });
            },
        );
    }

    /// Toggle Multi-Plane Overlay (MPO) asynchronously and log in changelog ledger.
    pub fn toggle_mpo(&mut self, disable: bool) {
        if self.mpo_inflight || self.is_rolling_back {
            return;
        }
        self.mpo_inflight = true;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::MpoUpdated {
                disable,
                result: Err(format!("MPO worker panic: {}", msg)),
            },
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let prev = backend.is_mpo_disabled();
                let res = crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    "gpu_mpo",
                    "GpuMpo:OverlayTestMode",
                    &crate::executor::engine::with_exact_priors(
                        if prev { "true" } else { "false" },
                        &[("HKLM", "SOFTWARE\\Microsoft\\Windows\\Dwm".into(), "OverlayTestMode")],
                        None,
                        &*backend,
                    ),
                    if disable { "true" } else { "false" },
                    || backend.set_mpo_disabled(disable),
                ).map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::MpoUpdated {
                    disable,
                    result: res,
                });
            },
        );
    }

    /// Return list of detected unique GPU hardware vendors.
    pub fn detected_gpu_vendors(&self) -> Vec<GpuVendor> {
        let mut vendors: Vec<GpuVendor> = Vec::new();
        for g in &self.gpus {
            if g.vendor != GpuVendor::Unknown && !vendors.contains(&g.vendor) {
                vendors.push(g.vendor);
            }
        }
        vendors
    }

    /// Toggle visibility of a tweak in views.
    pub fn toggle_hide_tweak(&mut self, id: String) {
        if self.hidden_tweaks.contains(&id) {
            self.hidden_tweaks.remove(&id);
        } else {
            self.hidden_tweaks.insert(id);
        }
    }

    /// Open transactional inspection modal for a specific single tweak ID without clobbering `pending_actions`.
    pub fn inspect_tweak(&mut self, id: &str) {
        if let Some(t) = self.tweaks.iter().find(|t| t.id == id) {
            self.inspected_tweak = Some((t.title.clone(), t.actions.clone()));
            self.show_diff_preview = true;
        }
    }

    /// Open the staged Diff Preview modal after refreshing pending actions & revert directions.
    pub fn open_diff_preview(&mut self) {
        self.inspected_tweak = None;
        self.refresh_pending_actions();
        self.show_diff_preview = true;
        self.read_preview_now();
    }

    /// Read what Windows has now for each pending action, on a worker (services and power
    /// settings start programs). Same order as `refresh_pending_actions`.
    fn read_preview_now(&mut self) {
        self.preview_gen += 1;
        self.preview_now.clear();
        let gen = self.preview_gen;
        let mut work: Vec<(TweakAction, Option<String>)> = Vec::new();
        for t in self.tweaks.iter() {
            if self.staged_transitions.contains_key(&t.id) || self.selected_tweaks.contains(&t.id) {
                work.extend(t.actions.iter().map(|a| (a.clone(), t.gpu_vendor.clone())));
            }
        }
        if work.is_empty() {
            return;
        }
        let lang = self.language;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::StatusUpdate(format!("Preview reader stopped: {msg}")),
            move |tx| {
                let same = crate::core::extra_i18n::trf(lang, "CliPreviewSame", &[]);
                let texts = work
                    .iter()
                    .map(|(a, vendor)| {
                        let now = crate::scanner::evaluate_action_with(&*backend, a, vendor.as_deref());
                        let text = crate::core::status_i18n::localize_scan_detail(lang, Some(&now.kind), &now.detail);
                        let text = if now.at_target == Some(true) { format!("{text} ({same})") } else { text };
                        crate::core::extra_i18n::trf(lang, "PreviewNow", &[&text])
                    })
                    .collect();
                let _ = tx.send(WorkerEvent::PreviewNow { gen, texts });
            },
        );
    }

    /// Capture low-latency snapshot asynchronously.
    pub fn refresh_latency(&mut self) {
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::StatusUpdate(format!("Latency refresh panic: {}", msg)),
            move |tx| {
                let snap = backend.capture_latency();
                let _ = tx.send(WorkerEvent::LatencyUpdated(snap));
            },
        );
    }

    /// Execute a full telemetry audit.
    pub fn run_telemetry_audit(&mut self) {
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::StatusUpdate(format!("Telemetry audit panic: {}", msg)),
            move |tx| {
                let audit = full_telemetry_audit_with(&*backend);
                let _ = tx.send(WorkerEvent::TelemetryAuditCompleted(audit));
            },
        );
    }

    /// Block known telemetry hosts in hosts file asynchronously and log in ledger.
    pub fn block_telemetry_hosts(&mut self) {
        if self.telemetry_hosts_inflight || self.is_rolling_back {
            return;
        }
        self.telemetry_hosts_inflight = true;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::TelemetryHostsBlocked(Err(format!("Hosts block panic: {}", msg))),
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let res = crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    "privacy_hosts_block",
                    "HostsBlock:TelemetryDomains",
                    "unblocked",
                    &format!(
                        "hosts:{}",
                        crate::executor::ps_runner::hosts_not_yet_blocked(
                            &backend.read_hosts_file().unwrap_or_default(),
                            TELEMETRY_HOSTS,
                        )
                        .join(",")
                    ),
                    || backend.block_telemetry_hosts(TELEMETRY_HOSTS),
                );
                let _ = tx.send(WorkerEvent::TelemetryHostsBlocked(res));
            },
        );
    }

    /// Disable known third-party background telemetry services asynchronously with ledger recording.
    pub fn neutralize_telemetry_services(&mut self) {
        if self.telemetry_services_inflight || self.is_rolling_back {
            return;
        }
        self.telemetry_services_inflight = true;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| {
                WorkerEvent::TelemetryServicesNeutralized(Err(format!(
                    "Service neutralize panic: {}",
                    msg
                )))
            },
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let mut disabled_count = 0usize;
                let ledger = StateLedger::new(&ledger_path).ok();
                for (svc, _) in KNOWN_TELEMETRY_SERVICES {
                    if let Some(prev_start) = backend.get_service_start_type(svc) {
                        if prev_start != 4 && crate::executor::engine::record_then_change(
                    ledger.as_ref(),
                    "privacy_neutralize_services",
                    &format!("ServiceState:{}", svc),
                    &prev_start.to_string(),
                    "4",
                    || backend.set_service_start_type(svc, 4),
                ).is_ok() {
                            disabled_count += 1;
                        }
                    }
                }
                let _ = tx.send(WorkerEvent::TelemetryServicesNeutralized(Ok(
                    disabled_count,
                )));
            },
        );
    }

    /// The one rule for every planner that chooses tweaks for the user (presets, "select all",
    /// privacy selection, the goal planner): never an Expert tweak, only Easy-mode tweaks in Easy
    /// mode. Each planner adds its own risk limit and calls `is_tweak_compatible_and_applicable`.
    /// The one preset engine as the window uses it: the profile's picks for this PC, minus what
    /// the user may not be given without asking (Expert, Easy mode) or what does not fit here.
    /// Presets, Auto-Tune and its plan list all show and apply exactly this list.
    pub fn preset_plan(&self, profile: crate::tools::automation::AutoTuneProfile) -> crate::tools::automation::AutoTunePlan {
        let mut plan = crate::tools::automation::create_auto_tune_plan_for(&self.tweaks, profile, self.machine());
        plan.recommended_tweak_ids.retain(|id| {
            self.tweaks
                .iter()
                .find(|t| &t.id == id)
                .is_some_and(|t| self.may_pick_for_user(t) && self.is_tweak_compatible_and_applicable(t))
        });
        plan.total_tweaks_to_apply = plan.recommended_tweak_ids.len();
        plan
    }

    /// This PC as the preset engine sees it.
    pub fn machine(&self) -> crate::tools::automation::Machine {
        let laptop = self.laptop_override.unwrap_or_else(|| {
            crate::hardware::profile::HwProfile::get().form == crate::hardware::profile::FormFactor::Laptop
        });
        crate::tools::automation::Machine { laptop }
    }

    pub(crate) fn may_pick_for_user(&self, t: &TweakDefinition) -> bool {
        !t.is_expert() && (self.mode != AppMode::Easy || t.easy_mode_included)
    }

    fn is_tweak_compatible_and_applicable(&self, t: &TweakDefinition) -> bool {
        let build = self
            .os_info
            .as_ref()
            .map(|o| o.build_number)
            .unwrap_or(19041);
        let edition = self
            .os_info
            .as_ref()
            .map(|o| o.edition.as_str())
            .unwrap_or("Pro");
        let vendors = self.detected_gpu_vendors();
        t.is_compatible(build, edition)
            && t.is_gpu_vendor_compatible(&vendors)
            && self
                .scan_index
                .get(&t.id)
                .and_then(|&i| self.scan_results.get(i))
                .is_none_or(|r| r.current_state != TweakState::NotApplicable)
    }

    /// Export currently selected forward tweaks (excluding `StageRevert`) to profile file.
    pub fn export_profile(&mut self) {
        let selected_ids = self.selection_for_profile();
        let path = self.profile_path.clone();
        match export_profile_with_settings(&path, &selected_ids, &self.changed_wintune_values()) {
            Ok(()) => {
                self.set_status_spec(StatusMessageSpec::ProfileSaved(
                    path.to_string_lossy().to_string(),
                ));
            }
            Err(e) => {
                self.set_status_spec(StatusMessageSpec::ProfileSaveFailed(e.to_string()));
            }
        }
    }

    /// Import a profile file, synchronize `staged_transitions` (Normal mode only), and preview actions.
    pub fn import_profile(&mut self) {
        let path = self.profile_path.clone();
        match import_profile_with_settings(&path) {
            Ok(profile) => {
                let ids = profile.selected_tweak_ids;
                // Settings are never applied by importing; the settings page asks first.
                self.wintune.import = (!profile.settings.is_empty()).then_some(profile.settings);
                let compatible_ids: HashSet<String> = self
                    .tweaks
                    .iter()
                    .filter(|t| self.is_tweak_compatible_and_applicable(t))
                    .map(|t| t.id.clone())
                    .collect();

                self.selected_tweaks.clear();
                self.staged_transitions.clear();
                let mut count = 0usize;
                let mut skipped = 0usize;
                for id in ids {
                    if compatible_ids.contains(&id) {
                        self.selected_tweaks.insert(id.clone());
                        if self.engine_mode == EngineMode::Normal {
                            self.staged_transitions
                                .insert(id, StagedTransition::StageApply);
                        }
                        count += 1;
                    } else {
                        skipped += 1;
                    }
                }
                self.refresh_pending_actions();
                self.set_status_spec(StatusMessageSpec::ProfileImported {
                    imported: count,
                    skipped,
                });
                if let Some(v) = &self.wintune.import {
                    let n = v.len().to_string();
                    let hint = crate::core::extra_i18n::trf(self.language, "WtImportHint", &[&n]);
                    self.set_status(hint);
                }
            }
            Err(e) => {
                self.set_status_spec(StatusMessageSpec::ProfileImportFailed(e.to_string()));
            }
        }
    }

    /// Apply an optimization preset aligned with AutoTuneProfile algorithms.
    pub fn apply_preset(&mut self, preset: PresetKind) {
        self.selected_tweaks.clear();
        self.staged_transitions.clear();
        let is_normal = self.engine_mode == EngineMode::Normal;
        let profile = match preset {
            PresetKind::Gaming => crate::tools::automation::AutoTuneProfile::GamingLowLatency,
            PresetKind::ProAudio => crate::tools::automation::AutoTuneProfile::ProAudioDpc,
            PresetKind::LaptopBattery => {
                crate::tools::automation::AutoTuneProfile::LaptopBatterySaving
            }
        };
        let plan = self.preset_plan(profile);
        for id in plan.recommended_tweak_ids {
            if let Some(t) = self.tweaks.iter().find(|t| t.id == id) {
                if self.may_pick_for_user(t)
                    && self.is_tweak_compatible_and_applicable(t)
                {
                    self.selected_tweaks.insert(id.clone());
                    if is_normal {
                        let live_optimized = self
                            .get_tweak_scan(&id)
                            .map(|r| r.current_state == TweakState::AlreadyOptimized)
                            .unwrap_or(false);
                        if !live_optimized {
                            self.staged_transitions
                                .insert(id, StagedTransition::StageApply);
                        }
                    }
                }
            }
        }

        self.set_status_spec(StatusMessageSpec::PresetActivated {
            kind: match preset {
                PresetKind::Gaming => PresetKey::Gaming,
                PresetKind::ProAudio => PresetKey::ProAudio,
                PresetKind::LaptopBattery => PresetKey::LaptopBattery,
            },
            count: self.selected_tweaks.len(),
        });
        self.refresh_pending_actions();

        if self.engine_mode == EngineMode::Instant && !self.selected_tweaks.is_empty() {
            self.execute_auto_tune_profile(profile);
        }
    }

    /// Privacy Shield "Select All": every eligible privacy/telemetry tweak, using the same
    /// category predicate as the Privacy list and the same safety rules as the matrix
    /// (risk below High, compatible with this OS/hardware, Easy-mode inclusion). Staging only
    /// happens in Normal engine mode for tweaks that are not already optimized.
    /// (v1.6.1 used a different substring test, ignored compatibility and staged in Instant mode.)
    pub fn select_privacy_tweaks(&mut self) {
        let is_normal = self.engine_mode == EngineMode::Normal;
        let ids: Vec<String> = self
            .tweaks
            .iter()
            .filter(|t| {
                crate::core::tweak_i18n::is_privacy_or_telemetry_category(&t.category)
                    && t.valuation.stability_risk < RiskLevel::High
                    && self.may_pick_for_user(t)
                    && self.is_tweak_compatible_and_applicable(t)
                    && self.get_tweak_scan(&t.id).is_some_and(|r| r.current_state != TweakState::NotApplicable)
            })
            .map(|t| t.id.clone())
            .collect();
        for id in &ids {
            self.selected_tweaks.insert(id.clone());
            if is_normal {
                let optimized = self.get_tweak_scan(id).is_some_and(|r| r.current_state == TweakState::AlreadyOptimized);
                if !optimized {
                    self.staged_transitions.insert(id.clone(), StagedTransition::StageApply);
                }
            }
        }
        self.refresh_pending_actions();
        self.set_status_spec(StatusMessageSpec::SelectedCount(self.selected_tweaks.len()));
    }

    /// Shared Advanced-Matrix filter used by the list, Select-All and Deselect-All so they can
    /// never disagree: accent/diacritic-folded match against raw and localized title, category,
    /// description and id, plus risk keywords ("safe", "low", "moderate", "high", "extreme")
    /// that match the tweak's actual stability risk.
    pub fn tweak_matches_query(
        &self,
        q: &MatrixQuery,
        id: &str,
        title: &str,
        category: &str,
        description: &str,
        stability: RiskLevel,
    ) -> bool {
        if q.folded.is_empty() {
            return true;
        }
        if q.risk == Some(stability) {
            return true;
        }
        [
            title,
            id,
            category,
            description,
            self.tweak_title(id, title),
            self.tweak_category(category),
            self.tweak_description(id, description),
        ]
        .iter()
        .any(|f| I18n::fold_search_str(f).contains(q.folded.as_str()))
    }

    /// Select filtered subset of tweaks matching query and category without affecting others (Invariant I1).
    pub fn select_filtered_tweaks(&mut self, query: &str, category: Option<&str>) {
        let is_normal = self.engine_mode == EngineMode::Normal;
        let filter = MatrixQuery::new(query);
        let eligible_ids: Vec<String> = self
            .tweaks
            .iter()
            .filter(|t| {
                if let Some(cat) = category {
                    if !t.category.as_str().eq_ignore_ascii_case(cat) {
                        return false;
                    }
                }
                if !self.tweak_matches_query(&filter, &t.id, &t.title, &t.category, &t.description, t.valuation.stability_risk) {
                    return false;
                }
                t.valuation.stability_risk < RiskLevel::High
                    && self.may_pick_for_user(t)
                    && self.is_tweak_compatible_and_applicable(t)
            })
            .map(|t| t.id.clone())
            .collect();

        for id in &eligible_ids {
            self.selected_tweaks.insert(id.clone());
            if is_normal {
                let live_optimized = self
                    .get_tweak_scan(id)
                    .map(|r| r.current_state == TweakState::AlreadyOptimized)
                    .unwrap_or(false);
                if !live_optimized {
                    self.staged_transitions
                        .insert(id.clone(), StagedTransition::StageApply);
                }
            }
        }
        self.refresh_pending_actions();
        self.set_status_spec(StatusMessageSpec::SelectedCount(self.selected_tweaks.len()));
    }

    /// Deselect filtered subset of tweaks matching query and category (Invariant I1).
    pub fn deselect_filtered_tweaks(&mut self, query: &str, category: Option<&str>) {
        let filter = MatrixQuery::new(query);
        let to_remove: Vec<String> = self
            .tweaks
            .iter()
            .filter(|t| {
                if let Some(cat) = category {
                    if !t.category.as_str().eq_ignore_ascii_case(cat) {
                        return false;
                    }
                }
                self.tweak_matches_query(&filter, &t.id, &t.title, &t.category, &t.description, t.valuation.stability_risk)
            })
            .map(|t| t.id.clone())
            .collect();

        for id in &to_remove {
            self.selected_tweaks.remove(id);
            self.staged_transitions.remove(id);
        }
        self.refresh_pending_actions();
        self.set_status_spec(StatusMessageSpec::SelectedCount(self.selected_tweaks.len()));
    }

    /// Idempotently toggle selection of an entire category while keeping staged_transitions in sync.
    pub fn toggle_category_selection(&mut self, tweak_ids: &[String], select: bool) {
        let is_normal = self.engine_mode == EngineMode::Normal;
        for id in tweak_ids {
            if select {
                self.selected_tweaks.insert(id.clone());
                if is_normal {
                    let live_optimized = self
                        .get_tweak_scan(id)
                        .map(|r| r.current_state == TweakState::AlreadyOptimized)
                        .unwrap_or(false);
                    if !live_optimized {
                        self.staged_transitions
                            .insert(id.clone(), StagedTransition::StageApply);
                    }
                }
            } else {
                self.selected_tweaks.remove(id);
                self.staged_transitions.remove(id);
            }
        }
        self.refresh_pending_actions();
        self.set_status_spec(StatusMessageSpec::SelectedCount(self.selected_tweaks.len()));
    }

    /// Revert all currently selected tweaks back to Windows default values.
    /// "Prove it": measure now on a worker. `after` = compare with the saved "before"
    /// measurement (Windows starts count only when they came after it).
    pub fn prove_measure(&mut self, after: bool) {
        if self.prove_running || (after && self.prove_before.is_none()) {
            return;
        }
        self.prove_running = true;
        let boots_after = if after { self.prove_before.as_ref().map(|b| b.taken_at) } else { None };
        let backend = Arc::clone(&self.backend);
        let plan = self.prove_plan;
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            WorkerEvent::ProveFailed,
            move |tx| {
                let set = crate::tools::prove::measure(&*backend, plan, boots_after);
                let _ = tx.send(WorkerEvent::ProveMeasured { after, set });
            },
        );
    }

    /// "Reset to Windows defaults": set the selected tweaks to the Windows defaults from the
    /// catalog. Recorded in the history like any change, so it can be undone.
    pub fn reset_selected_to_windows_default(&mut self) {
        if self.is_applying || self.is_rolling_back || !self.in_flight_tweaks.is_empty() {
            return;
        }
        let ids: Vec<String> = self.selected_tweaks.iter().cloned().collect();
        if ids.is_empty() {
            self.set_status_spec(StatusMessageSpec::NothingStaged);
            return;
        }
        self.is_applying = true;
        self.set_status_spec(StatusMessageSpec::BatchApplying { apply_count: 0, revert_count: ids.len() });
        let lang = self.language;
        let backend = Arc::clone(&self.backend);
        let tweaks = Arc::clone(&self.tweaks);
        let ledger_path = self.ledger_path.clone();
        let via_agent = self.via_agent();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::ApplyCompleted(Err(format!("Reset worker panic: {msg}"))),
            move |tx| {
                let res = if via_agent {
                    reset_via_agent(&ids, &tweaks, &*backend, lang)
                } else {
                    StateLedger::new(&ledger_path)
                        .and_then(|l| crate::executor::engine::reset_to_windows_default_with(&ids, &tweaks, &l, &*backend))
                        .map_err(|e| crate::core::wintune_i18n::error_text(&e, lang))
                };
                let changed: Vec<_> = tweaks.iter().filter(|t| ids.contains(&t.id)).collect();
                let outcome = crate::executor::live_effect::refresh(&changed, &*backend);
                let _ = tx.send(WorkerEvent::ApplyCompleted(res));
                let _ = tx.send(WorkerEvent::LiveRefreshed { ids, outcome, skipped: 0 });
            },
        );
    }

    pub fn revert_selected(&mut self) {
        if self.is_applying || self.is_rolling_back || !self.in_flight_tweaks.is_empty() {
            return;
        }
        match self.engine_mode {
            EngineMode::Normal => {
                let selected: Vec<String> = self.selected_tweaks.iter().cloned().collect();
                if selected.is_empty() {
                    self.set_status_spec(StatusMessageSpec::NothingStaged);
                    return;
                }
                for id in &selected {
                    let live_optimized = self
                        .get_tweak_scan(id)
                        .map(|r| r.current_state == TweakState::AlreadyOptimized)
                        .unwrap_or(false);
                    if live_optimized {
                        self.staged_transitions
                            .insert(id.clone(), StagedTransition::StageRevert);
                    } else {
                        // Nothing to revert here: it must not be applied instead.
                        self.staged_transitions.remove(id);
                        self.selected_tweaks.remove(id);
                    }
                }
                self.refresh_pending_actions();
                self.set_status_spec(StatusMessageSpec::StagedCount(
                    self.staged_transitions.len(),
                ));
            }
            EngineMode::Instant => {
                let to_revert: Vec<String> = self
                    .selected_tweaks
                    .iter()
                    .filter(|id| {
                        self.get_tweak_scan(id)
                            .map(|r| r.current_state == TweakState::AlreadyOptimized)
                            .unwrap_or(false)
                    })
                    .cloned()
                    .collect();
                if to_revert.is_empty() {
                    self.set_status_spec(StatusMessageSpec::ActionMessage(
                        "No selected tweaks require reversion.".into(),
                    ));
                    return;
                }
                // Only what is reverted: anything else selected would be applied along with it.
                self.staged_transitions =
                    to_revert.iter().map(|id| (id.clone(), StagedTransition::StageRevert)).collect();
                self.selected_tweaks = to_revert.into_iter().collect();
                self.apply_selected();
            }
        }
    }

    /// Select all applicable low/moderate-risk tweaks matching the current mode (`High`/`Extreme` require explicit opt-in).
    pub fn select_all(&mut self) {
        self.selected_tweaks.clear();
        self.staged_transitions.clear();
        let is_normal = self.engine_mode == EngineMode::Normal;
        let eligible_ids: Vec<String> = self
            .tweaks
            .iter()
            .filter(|t| {
                t.valuation.stability_risk < RiskLevel::High
                    && self.may_pick_for_user(t)
                    && self.is_tweak_compatible_and_applicable(t)
            })
            .map(|t| t.id.clone())
            .collect();
        for id in eligible_ids {
            self.selected_tweaks.insert(id.clone());
            if is_normal {
                self.staged_transitions
                    .insert(id, StagedTransition::StageApply);
            }
        }
        self.refresh_pending_actions();
        self.set_status_spec(StatusMessageSpec::SelectedCount(self.selected_tweaks.len()));
    }

    /// Deselect all tweaks.
    pub fn deselect_all(&mut self) {
        self.selected_tweaks.clear();
        self.staged_transitions.clear();
        self.refresh_pending_actions();
        self.set_status_spec(StatusMessageSpec::DeselectedAll);
    }

    /// Recompute pending mutations & direction flags for diff modal inspection.
    pub fn refresh_pending_actions(&mut self) {
        let mut actions = Vec::new();
        let mut items = Vec::new();
        for t in self.tweaks.iter() {
            let transition = self.staged_transitions.get(&t.id).copied();
            if transition.is_some() || self.selected_tweaks.contains(&t.id) {
                let is_revert = transition == Some(StagedTransition::StageRevert);
                for a in &t.actions {
                    actions.push(a.clone());
                    items.push((a.clone(), is_revert));
                }
            }
        }
        self.pending_actions = actions;
        self.pending_items = items;
    }

    /// Reload the newest [`LEDGER_PAGE`] ledger rows on a worker (D3 / F-21: this ran SQLite on
    /// the UI thread after every change, with no row limit). Requests while a read is running
    /// are coalesced into one follow-up read.
    pub fn refresh_ledger(&mut self) {
        if self.ledger_refresh_inflight {
            self.ledger_refresh_again = true;
            return;
        }
        self.ledger_refresh_inflight = true;
        let path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::LedgerLoaded(Err(format!("ledger reader stopped: {msg}"))),
            move |tx| {
                let res = StateLedger::new(&path)
                    .and_then(|l| Ok((l.history_page(LEDGER_PAGE, 0)?, l.count_active()?)))
                    .map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::LedgerLoaded(res));
            },
        );
    }

    // =========================================================================
    // v0.7.0 Platform Hardware, Power, Explorer, Cleanup, Apps & Startup Actions
    // =========================================================================

    /// Refresh SMBIOS RAM DIMMs, storage volumes, UEFI/SecureBoot/VBS/HVCI, power schemes & hibernation asynchronously.
    pub fn refresh_platform_inventory(&mut self) {
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::StatusUpdate(format!("Platform inventory panic: {}", msg)),
            move |tx| {
                let sec = backend.detect_platform_security();
                let dimms = sec.ram_dimms.clone();
                let volumes = sec.volumes.clone();
                let schemes = backend.list_power_schemes();
                let hib = backend.query_hibernation_status();
                let _ = tx.send(WorkerEvent::PlatformInventoryLoaded {
                    dimms,
                    volumes,
                    sec,
                    schemes,
                    hib,
                });
            },
        );
    }

    /// Switch active Windows power plan asynchronously via native `powrprof.dll`.
    pub fn set_active_power_plan(&mut self, guid: String) {
        if self.power_scheme_inflight || self.is_rolling_back {
            return;
        }
        self.power_scheme_inflight = true;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let backend_err = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::PowerActionCompleted {
                kind: PowerActionKind::Scheme,
                schemes: backend_err.list_power_schemes(),
                hib: backend_err.query_hibernation_status(),
                msg: Err(format!("Power plan panic: {}", msg)),
            },
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let msg = match read_active_scheme_prior(&*backend).and_then(|prev| {
                    crate::executor::engine::record_then_change(
                        StateLedger::new(&ledger_path).ok().as_ref(),
                        "power_active_scheme",
                        "PowerCfg:ActiveScheme",
                        &prev,
                        &guid,
                        || backend.set_active_power_scheme(&guid),
                    )
                }) {
                    Ok(()) => {
                        Ok(format!("Activated power scheme {}.", guid))
                    }
                    Err(e) => Err(format!("Failed to set power plan: {}", e)),
                };
                let schemes = backend.list_power_schemes();
                let hib = backend.query_hibernation_status();
                let _ = tx.send(WorkerEvent::PowerActionCompleted {
                    kind: PowerActionKind::Scheme,
                    schemes,
                    hib,
                    msg,
                });
            },
        );
    }

    /// Create and activate the tuned `WinBlast0 Ultimate Performance` power scheme asynchronously.
    pub fn activate_winblast_ultimate_power_plan(&mut self) {
        if self.power_scheme_inflight || self.is_rolling_back {
            return;
        }
        self.power_scheme_inflight = true;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let backend_err = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::PowerActionCompleted {
                kind: PowerActionKind::Scheme,
                schemes: backend_err.list_power_schemes(),
                hib: backend_err.query_hibernation_status(),
                msg: Err(format!("Ultimate power plan panic: {}", msg)),
            },
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let msg = match read_active_scheme_prior(&*backend).and_then(|prev| {
                    crate::executor::engine::record_then_change(
                        StateLedger::new(&ledger_path).ok().as_ref(),
                        "power_ultimate_plan",
                        "PowerCfg:UltimateScheme",
                        &prev,
                        "WinBlast0 Ultimate Performance",
                        || backend.create_and_activate_performance_plan(),
                    )
                }) {
                    Ok(guid) => {
                        Ok(format!("WinBlast0 Ultimate Performance active ({}).", guid))
                    }
                    Err(e) => Err(format!("Power plan error: {}", e)),
                };
                let schemes = backend.list_power_schemes();
                let hib = backend.query_hibernation_status();
                let _ = tx.send(WorkerEvent::PowerActionCompleted {
                    kind: PowerActionKind::Scheme,
                    schemes,
                    hib,
                    msg,
                });
            },
        );
    }

    /// Enable or disable `hiberfil.sys` via `CallNtPowerInformation(SystemReserveHiberFile)`.
    pub fn toggle_hibernation(&mut self, enable: bool) {
        if self.hibernation_inflight || self.is_rolling_back {
            return;
        }
        self.hibernation_inflight = true;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let backend_err = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::PowerActionCompleted {
                kind: PowerActionKind::Hibernation,
                schemes: backend_err.list_power_schemes(),
                hib: backend_err.query_hibernation_status(),
                msg: Err(format!("Hibernation panic: {}", msg)),
            },
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let prev = backend.query_hibernation_status().hibernation_enabled;
                let (hib, msg) = match crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    "power_hibernation",
                    "PowerCfg:Hibernation",
                    &crate::executor::engine::with_exact_priors(
                        if prev { "enabled" } else { "disabled" },
                        &[(
                            "HKLM",
                            "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Power".into(),
                            "HiberbootEnabled",
                        )],
                        None,
                        &*backend,
                    ),
                    if enable { "enabled" } else { "disabled" },
                    || backend.set_hibernation_enabled(enable),
                ) {
                    Ok(new_hib) => {
                        (
                            new_hib,
                            Ok(format!(
                                "Hibernation {}.",
                                if enable {
                                    "enabled"
                                } else {
                                    "disabled (hiberfil.sys freed)"
                                }
                            )),
                        )
                    }
                    Err(e) => (
                        backend.query_hibernation_status(),
                        Err(format!("Hibernation error: {}", e)),
                    ),
                };
                let schemes = backend.list_power_schemes();
                let _ = tx.send(WorkerEvent::PowerActionCompleted {
                    kind: PowerActionKind::Hibernation,
                    schemes,
                    hib,
                    msg,
                });
            },
        );
    }

    /// Disable USB Root Hub selective suspend & D3 idle across enumerated USB hubs.
    pub fn toggle_usb_power_saving(&mut self, disable_power_saving: bool) {
        if self.usb_power_inflight || self.is_rolling_back {
            return;
        }
        self.usb_power_inflight = true;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let backend_err = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::PowerActionCompleted {
                kind: PowerActionKind::UsbPower,
                schemes: backend_err.list_power_schemes(),
                hib: backend_err.query_hibernation_status(),
                msg: Err(format!("USB power panic: {}", msg)),
            },
            move |tx| {
                const USB_SUB: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
                const USB_SET: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";
                let _g = crate::executor::engine::mutation_guard();
                let prev_enabled = match backend.read_power_setting_index(None, USB_SUB, USB_SET) {
                    Ok((ac, _)) => ac != 0,
                    Err(e) => {
                        let _ = tx.send(WorkerEvent::PowerActionCompleted {
                            kind: PowerActionKind::UsbPower,
                            schemes: backend.list_power_schemes(),
                            hib: backend.query_hibernation_status(),
                            msg: Err(format!(
                                "USB power update failed: the current setting could not be read, so nothing was changed ({e})"
                            )),
                        });
                        return;
                    }
                };
                let hubs: Vec<(&str, String, &str)> = backend
                    .usb_hub_power_keys()
                    .into_iter()
                    .flat_map(|key| {
                        ["EnhancedPowerManagementEnabled", "AllowIdleIrpInD3", "DeviceIdleEnabled"]
                            .map(|name| ("HKLM", key.clone(), name))
                    })
                    .collect();
                let original = crate::executor::engine::with_exact_priors(
                    if prev_enabled { "enabled" } else { "disabled" },
                    &hubs,
                    Some((USB_SUB, USB_SET)),
                    &*backend,
                );
                let msg =
                    match crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    "power_usb_hub_idle",
                    "PowerCfg:UsbPowerSaving",
                    &original,
                    if disable_power_saving {
                    "disabled"
                    } else {
                    "enabled"
                    },
                    || backend.set_usb_power_saving_enabled(!disable_power_saving),
                ) {
                        Ok(n) => {
                            Ok(format!(
                            "Updated {} USB Root Hub controller power states (power saving {}).",
                            n,
                            if disable_power_saving { "disabled" } else { "enabled" }
                        ))
                        }
                        Err(e) => Err(format!("USB power update failed: {}", e)),
                    };
                let schemes = backend.list_power_schemes();
                let hib = backend.query_hibernation_status();
                let _ = tx.send(WorkerEvent::PowerActionCompleted {
                    kind: PowerActionKind::UsbPower,
                    schemes,
                    hib,
                    msg,
                });
            },
        );
    }

    /// Restart `explorer.exe` cleanly under the non-elevated desktop shell token.
    pub fn restart_explorer_safely(&mut self) {
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::ExplorerRestarted(Err(format!("Explorer restart panic: {}", msg))),
            move |tx| {
                let res = backend.restart_explorer_safely().map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::ExplorerRestarted(res));
            },
        );
    }

    /// Scan 8 safe disk cleanup targets asynchronously without deleting anything.
    pub fn scan_clean_targets_async(&mut self) {
        if self.clean_scan_inflight {
            return;
        }
        self.clean_scan_inflight = true;
        self.clean_apps_inflight += 1;
        self.sync_clean_apps_busy();
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            WorkerEvent::CleanScanFailed,
            move |tx| {
                let targets = backend.scan_clean_targets();
                let _ = tx.send(WorkerEvent::CleanTargetsScanned(targets));
            },
        );
    }

    /// Toggle whether a cleanup target kind is selected for cleaning.
    pub fn toggle_clean_target(&mut self, kind: CleanTargetKind) {
        if let Some(t) = self.clean_targets.iter_mut().find(|t| t.kind == kind) {
            t.selected = !t.selected;
        }
    }

    /// Select all cleanup target kinds.
    pub fn select_all_clean_targets(&mut self) {
        for t in self.clean_targets.iter_mut() {
            t.selected = true;
        }
    }

    /// Deselect all cleanup target kinds.
    pub fn deselect_all_clean_targets(&mut self) {
        for t in self.clean_targets.iter_mut() {
            t.selected = false;
        }
    }

    /// Execute deletion of currently checked cleanup targets asynchronously.
    pub fn execute_clean_selected(&mut self) {
        if self.clean_apps_mutating {
            return;
        }
        let kinds: Vec<CleanTargetKind> = self
            .clean_targets
            .iter()
            .filter(|t| t.selected)
            .map(|t| t.kind)
            .collect();
        if kinds.is_empty() {
            self.set_status_spec(StatusMessageSpec::NoCleanupSelected);
            return;
        }
        self.clean_apps_mutating = true;
        self.clean_apps_inflight += 1;
        self.sync_clean_apps_busy();
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::CleanExecuted(Err(format!("Cleanup worker panic: {}", msg))),
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let res = backend
                    .execute_clean_targets(&kinds)
                    .map_err(|e| e.to_string());
                if let Ok(ref rep) = res {
                    record_history_row(&ledger_path, |l| {
                        l.record_change(
                            "disk_cleanup",
                            "CleanTargets:Execute",
                            &format!("{} targets", kinds.len()),
                            &format!(
                                "{:.1} MB ({} files)",
                                rep.total_freed_bytes as f64 / (1024.0 * 1024.0),
                                rep.total_deleted_files
                            ),
                        )
                    });
                }
                let _ = tx.send(WorkerEvent::CleanExecuted(res));
            },
        );
    }

    /// Refresh installed AppX packages (with Core OS classification), DISM optional features, & OneDrive KFM guard.
    pub fn scan_appx_and_features_async(&mut self) {
        if self.appx_scan_inflight {
            return;
        }
        self.appx_scan_inflight = true;
        self.clean_apps_inflight += 1;
        self.sync_clean_apps_busy();
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            WorkerEvent::AppxScanFailed,
            move |tx| {
                let appx = backend.list_installed_appx_detailed();
                let features = backend.list_optional_features().unwrap_or_default();
                let kfm_warn = backend.check_onedrive_kfm_active();
                let _ = tx.send(WorkerEvent::AppxAndFeaturesLoaded {
                    appx,
                    features,
                    kfm_warn,
                });
            },
        );
    }

    /// Toggle check selection for a single AppX package (refuses ProtectedCore packages).
    pub fn toggle_appx_selection(&mut self, family: String) {
        let is_core = self
            .installed_appx
            .iter()
            .find(|p| p.family_name == family)
            .is_some_and(|p| {
                p.safety_tier == crate::tools::features_apps::AppxSafetyTier::ProtectedCore
            });
        if is_core {
            return;
        }
        if !self.selected_appx.remove(&family) {
            self.selected_appx.insert(family);
        }
    }

    /// Check all installed SafeBloat + AiBloat AppX packages (strictly skipping Caution & ProtectedCore).
    pub fn select_safe_and_ai_appx(&mut self) {
        use crate::tools::features_apps::AppxSafetyTier;
        self.selected_appx.clear();
        for p in &self.installed_appx {
            if matches!(
                p.safety_tier,
                AppxSafetyTier::SafeBloat | AppxSafetyTier::AiBloat
            ) {
                self.selected_appx.insert(p.family_name.clone());
            }
        }
    }

    /// Select AppX packages matching search query. If query is empty, selects all un-protected packages.
    pub fn select_filtered_appx(&mut self, query: &str) {
        use crate::tools::features_apps::AppxSafetyTier;
        let q = query.trim().to_lowercase();
        self.selected_appx.clear();
        for p in &self.installed_appx {
            if p.safety_tier == AppxSafetyTier::ProtectedCore {
                continue;
            }
            if q.is_empty()
                || p.short_name.to_lowercase().contains(&q)
                || p.family_name.to_lowercase().contains(&q)
            {
                self.selected_appx.insert(p.family_name.clone());
            }
        }
    }

    /// Uninstall selected AppX packages in one batched PowerShell call asynchronously.
    pub fn remove_selected_appx_async(&mut self) {
        if self.clean_apps_mutating {
            return;
        }
        let fams: Vec<String> = self.selected_appx.iter().cloned().collect();
        if fams.is_empty() {
            return;
        }
        self.clean_apps_mutating = true;
        self.clean_apps_inflight += 1;
        self.sync_clean_apps_busy();
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::AppxBatchRemoved(Err(format!("AppX worker panic: {}", msg))),
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let res = backend
                    .remove_appx_batch(&fams, true)
                    .map_err(|e| e.to_string());
                if let Ok(n) = res {
                    record_history_row(&ledger_path, |l| {
                        l.record_change(
                            "appx_batch_remove",
                            "AppXBatch:RemoveAllUsers",
                            &format!("{} selected", fams.len()),
                            &format!("{} removed", n),
                        )
                    });
                }
                let _ = tx.send(WorkerEvent::AppxBatchRemoved(res));
            },
        );
    }

    /// Enable or disable a Windows Optional Feature / Capability cleanly via serialized DISM worker.
    pub fn toggle_optional_feature_async(
        &mut self,
        name: String,
        kind: OptionalFeatureKind,
        enable: bool,
    ) {
        if self.clean_apps_mutating {
            return;
        }
        self.clean_apps_mutating = true;
        self.clean_apps_inflight += 1;
        self.sync_clean_apps_busy();
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let panic_name = name.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::FeatureToggled {
                name: panic_name,
                result: Err(format!("Feature worker panic: {}", msg)),
            },
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let pfx = name.split_once("~~~~").map(|(p, _)| p).unwrap_or(&name);
                let Some(prev_enabled) = backend
                    .list_optional_features()
                    .ok()
                    .and_then(|feats| {
                        feats.into_iter().find(|f| {
                            f.name.eq_ignore_ascii_case(&name)
                                || f.name
                                    .split_once("~~~~")
                                    .map(|(p, _)| p)
                                    .unwrap_or(&f.name)
                                    .eq_ignore_ascii_case(pfx)
                        })
                    })
                    .map(|f| {
                        matches!(
                            f.state,
                            FeatureInstallState::Enabled | FeatureInstallState::EnablePending
                        )
                    })
                else {
                    let result = Err(format!(
                        "The current state of {name} could not be read, so it was not changed."
                    ));
                    let _ = tx.send(WorkerEvent::FeatureToggled { name, result });
                    return;
                };
                let result = crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    &format!("feature_{}", name),
                    &format!(
                    "WindowsFeature:{:?}|{}",
                    kind,
                    crate::core::reg_helpers::escape_pipe(&name)
                    ),
                    &prev_enabled.to_string(),
                    &enable.to_string(),
                    || backend.set_optional_feature(&name, kind, enable),
                )
                    .map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::FeatureToggled { name, result });
            },
        );
    }

    /// Safely uninstall OneDrive (refusing if Known Folder Move Desktop/Documents backup is active).
    pub fn uninstall_onedrive_async(&mut self) {
        if self.clean_apps_mutating {
            return;
        }
        self.clean_apps_mutating = true;
        self.clean_apps_inflight += 1;
        self.sync_clean_apps_busy();
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::OneDriveEdgeResult(Err(format!("OneDrive worker panic: {}", msg))),
            move |tx| {
                let res = crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    "app_onedrive_remove",
                    "App:OneDrive",
                    "Installed",
                    "Removed (KFM Checked)",
                    || backend.uninstall_onedrive_safe(),
                );
                let _ = tx.send(WorkerEvent::OneDriveEdgeResult(res));
            },
        );
    }

    /// Uninstall Microsoft Edge non-destructively while keeping WebView2 runtime intact.
    pub fn remove_edge_async(&mut self) {
        if self.clean_apps_mutating {
            return;
        }
        self.clean_apps_mutating = true;
        self.clean_apps_inflight += 1;
        self.sync_clean_apps_busy();
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::OneDriveEdgeResult(Err(format!("Edge worker panic: {}", msg))),
            move |tx| {
                // Recorded before it runs and under the mutation lock (write-ahead ledger).
                let res = crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    "app_edge_remove",
                    "App:EdgeBrowser",
                    "Installed",
                    "Removed (WebView2 Preserved)",
                    || backend.remove_edge_preserve_webview2(),
                );
                let _ = tx.send(WorkerEvent::OneDriveEdgeResult(res));
            },
        );
    }

    /// Toggle curated WinGet package checkbox.
    pub fn toggle_winget_selection(&mut self, pkg_id: String) {
        if !self.selected_winget.remove(&pkg_id) {
            self.selected_winget.insert(pkg_id);
        }
    }

    /// Install checked WinGet tools silently in background worker.
    pub fn install_selected_winget_async(&mut self) {
        if self.clean_apps_mutating {
            return;
        }
        let ids: Vec<String> = self.selected_winget.iter().cloned().collect();
        if ids.is_empty() {
            return;
        }
        self.clean_apps_mutating = true;
        self.clean_apps_inflight += 1;
        self.sync_clean_apps_busy();
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::WinGetInstallResult(Err(format!("WinGet worker panic: {}", msg))),
            move |tx| {
                let mut ok_count = 0usize;
                let mut errs = Vec::new();
                for id in &ids {
                    match backend.winget_install_package(id) {
                        Ok(_) => ok_count += 1,
                        Err(e) => errs.push(format!("{}: {}", id, e)),
                    }
                }
                let res = if errs.is_empty() {
                    Ok(format!(
                        "Successfully installed {} WinGet packages.",
                        ok_count
                    ))
                } else {
                    Err(format!(
                        "Installed {}/{} packages; errors: {}",
                        ok_count,
                        ids.len(),
                        errs.join("; ")
                    ))
                };
                let _ = tx.send(WorkerEvent::WinGetInstallResult(res));
            },
        );
    }

    /// Scan all 4 Startup sources, live Scheduled Tasks, and Win32 Services asynchronously.
    pub fn scan_startup_and_tasks_async(&mut self) {
        if self.startup_scan_inflight {
            return;
        }
        self.startup_scan_inflight = true;
        self.startup_tasks_inflight += 1;
        self.sync_startup_tasks_busy();
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            WorkerEvent::StartupScanFailed,
            move |tx| {
                let startup = backend.list_startup_entries().unwrap_or_default();
                let tasks = backend.list_live_tasks();
                let services = backend.list_live_services().unwrap_or_default();
                let _ = tx.send(WorkerEvent::StartupAndTasksLoaded {
                    startup,
                    tasks,
                    services,
                });
            },
        );
    }

    /// Toggle an individual startup entry via 12-byte `StartupApproved` / UWP State / Task API.
    pub fn toggle_startup_entry_async(&mut self, id: String, enable: bool) {
        if self.startup_mutating {
            return;
        }
        let Some(entry) = self.startup_entries.iter().find(|e| e.id == id).cloned() else {
            return;
        };
        self.startup_mutating = true;
        self.startup_tasks_inflight += 1;
        self.sync_startup_tasks_busy();
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::StartupEntryToggled(Err(format!("Startup worker panic: {}", msg))),
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let live_entry = backend
                    .list_startup_entries()
                    .ok()
                    .and_then(|list| list.into_iter().find(|e| e.id == entry.id))
                    .unwrap_or(entry);
                let prev_enabled = live_entry.enabled;
                let res = match crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    &format!("startup_{}", live_entry.name),
                    &format!(
                    "StartupApproved:{}",
                    crate::core::reg_helpers::escape_pipe(&live_entry.id)
                    ),
                    &prev_enabled.to_string(),
                    &enable.to_string(),
                    || backend.set_startup_entry_enabled(&live_entry, enable),
                ) {
                    Ok(()) => {
                        Ok(format!(
                            "Startup item '{}' {}.",
                            live_entry.name,
                            if enable { "enabled" } else { "disabled" }
                        ))
                    }
                    Err(e) => Err(format!("Failed to update '{}': {}", live_entry.name, e)),
                };
                let _ = tx.send(WorkerEvent::StartupEntryToggled(res));
            },
        );
    }

    /// Toggle any scheduled task Enabled / Disabled asynchronously.
    pub fn toggle_live_task_async(&mut self, task_path: String, enable: bool) {
        if self.startup_mutating {
            return;
        }
        self.startup_mutating = true;
        self.startup_tasks_inflight += 1;
        self.sync_startup_tasks_busy();
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::ScheduledTaskRunResult(Err(format!("Task worker panic: {}", msg))),
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let res = match backend.get_task_enabled(&task_path).ok_or_else(|| {
                    "its current state could not be read, so it was not changed".to_string()
                }).and_then(|prev_enabled| crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    "scheduled_task_toggle",
                    &format!("ScheduledTask:{}", task_path),
                    &prev_enabled.to_string(),
                    &enable.to_string(),
                    || backend.set_scheduled_task_enabled(&task_path, enable),
                )) {
                    Ok(()) => {
                        Ok(format!(
                            "Task '{}' {}.",
                            task_path,
                            if enable { "enabled" } else { "disabled" }
                        ))
                    }
                    Err(e) => Err(format!("Task error '{}': {}", task_path, e)),
                };
                let _ = tx.send(WorkerEvent::ScheduledTaskRunResult(res));
            },
        );
    }

    /// Run a scheduled task immediately via backend.
    pub fn run_live_task_async(&mut self, task_path: String) {
        if self.startup_mutating {
            return;
        }
        self.startup_mutating = true;
        self.startup_tasks_inflight += 1;
        self.sync_startup_tasks_busy();
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::ScheduledTaskRunResult(Err(format!("Task run panic: {}", msg))),
            move |tx| {
                let res = backend
                    .run_scheduled_task(&task_path)
                    .map(|()| format!("Triggered scheduled task '{}'.", task_path))
                    .map_err(|e| format!("Failed to run task '{}': {}", task_path, e));
                let _ = tx.send(WorkerEvent::ScheduledTaskRunResult(res));
            },
        );
    }

    /// Toggle selection of a startup entry for batch operations.
    pub fn toggle_startup_entry_selection(&mut self, id: String) {
        if !self.selected_startup_entries.remove(&id) {
            self.selected_startup_entries.insert(id);
        }
    }

    /// Select all startup entries matching query, hide_microsoft, and status filter (Invariant I1).
    pub fn select_all_filtered_startup(
        &mut self,
        query: &str,
        hide_ms: bool,
        filter: StartupStatusFilter,
    ) {
        // Same text match as the list, and only rows that can be switched at all.
        let q = crate::core::i18n::I18n::fold_search_str(query.trim());
        let hit = |t: &str| q.is_empty() || crate::core::i18n::I18n::fold_search_str(t).contains(&q);
        self.selected_startup_entries.clear();
        for e in &self.startup_entries {
            if (hide_ms && e.is_microsoft) || e.policy_locked || crate::ui_slint::views::startup::is_run_once(e) {
                continue;
            }
            let status_ok = match filter {
                StartupStatusFilter::All => true,
                StartupStatusFilter::ActiveOnly => e.enabled,
                StartupStatusFilter::InactiveOnly => !e.enabled,
            };
            if status_ok && (hit(&e.name) || hit(&e.command)) {
                self.selected_startup_entries.insert(e.id.clone());
            }
        }
    }

    /// Deselect all startup entries.
    pub fn deselect_all_startup(&mut self) {
        self.selected_startup_entries.clear();
    }

    /// Batch enable or disable selected startup entries asynchronously via worker.
    pub fn batch_toggle_selected_startup_async(&mut self, enable: bool) {
        if self.startup_mutating {
            return;
        }
        let ids: Vec<String> = self.selected_startup_entries.iter().cloned().collect();
        if ids.is_empty() {
            return;
        }
        self.startup_mutating = true;
        self.startup_tasks_inflight += 1;
        self.sync_startup_tasks_busy();

        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let entries = self.startup_entries.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| {
                WorkerEvent::StartupBatchToggled(Err(format!(
                    "Batch startup worker panic: {}",
                    msg
                )))
            },
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let mut updated = 0;
                let ledger = StateLedger::new(&ledger_path).ok();
                for id in &ids {
                    if let Some(entry) = entries.iter().find(|e| &e.id == id) {
                        let prev_enabled = entry.enabled;
                        if crate::executor::engine::record_then_change(
                    ledger.as_ref(),
                    &format!("startup_{}", entry.name),
                    &format!(
                    "StartupApproved:{}",
                    crate::core::reg_helpers::escape_pipe(&entry.id)
                    ),
                    &prev_enabled.to_string(),
                    &enable.to_string(),
                    || backend.set_startup_entry_enabled(entry, enable),
                ).is_ok() {
                            updated += 1;
                        }
                    }
                }
                let _ = tx.send(WorkerEvent::StartupBatchToggled(Ok((updated, enable))));
            },
        );
    }

    /// Toggle selection of a scheduled task for batch operations.
    pub fn toggle_scheduled_task_selection(&mut self, path: String) {
        if !self.selected_scheduled_tasks.remove(&path) {
            self.selected_scheduled_tasks.insert(path);
        }
    }

    /// Select all scheduled tasks matching query, hide_microsoft, and status filter (Invariant I1).
    pub fn select_all_filtered_tasks(
        &mut self,
        query: &str,
        hide_ms: bool,
        filter: StartupStatusFilter,
    ) {
        let q = crate::core::i18n::I18n::fold_search_str(query.trim());
        let hit = |t: &str| q.is_empty() || crate::core::i18n::I18n::fold_search_str(t).contains(&q);
        self.selected_scheduled_tasks.clear();
        for t in &self.scheduled_tasks {
            if hide_ms && t.is_microsoft {
                continue;
            }
            let status_ok = match filter {
                StartupStatusFilter::All => true,
                StartupStatusFilter::ActiveOnly => t.enabled,
                StartupStatusFilter::InactiveOnly => !t.enabled,
            };
            if status_ok && (hit(&t.task_name) || hit(&t.task_path)) {
                self.selected_scheduled_tasks.insert(t.task_path.clone());
            }
        }
    }

    /// Deselect all scheduled tasks.
    pub fn deselect_all_tasks(&mut self) {
        self.selected_scheduled_tasks.clear();
    }

    /// Batch enable or disable selected scheduled tasks asynchronously via worker.
    pub fn batch_toggle_selected_tasks_async(&mut self, enable: bool) {
        if self.startup_mutating {
            return;
        }
        let paths: Vec<String> = self.selected_scheduled_tasks.iter().cloned().collect();
        if paths.is_empty() {
            return;
        }
        self.startup_mutating = true;
        self.startup_tasks_inflight += 1;
        self.sync_startup_tasks_busy();

        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::TasksBatchToggled(Err(format!("Batch tasks worker panic: {}", msg))),
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let mut updated = 0;
                let ledger = StateLedger::new(&ledger_path).ok();
                for task_path in &paths {
                    let Some(prev_enabled) = backend.get_task_enabled(task_path) else {
                        // Unreadable: no known prior to record, so it is left unchanged.
                        tracing::warn!("task {task_path}: state unreadable, not changed");
                        continue;
                    };
                    if crate::executor::engine::record_then_change(
                    ledger.as_ref(),
                    "scheduled_task_batch_toggle",
                    &format!("ScheduledTask:{}", task_path),
                    &prev_enabled.to_string(),
                    &enable.to_string(),
                    || backend.set_scheduled_task_enabled(task_path, enable),
                )
                        .is_ok()
                    {
                        updated += 1;
                    }
                }
                let _ = tx.send(WorkerEvent::TasksBatchToggled(Ok((updated, enable))));
            },
        );
    }

    /// Update a live Win32 service startup mode (`2=Auto, 3=Manual, 4=Disabled`) with Core OS service protection.
    pub fn set_live_service_start_async(&mut self, service_name: String, start_type: u32) {
        if start_type == 4 && crate::tools::startup::is_protected_core_service(&service_name) {
            self.set_status_spec(StatusMessageSpec::ServiceCriticalRefused(service_name));
            return;
        }
        if self.startup_mutating {
            return;
        }
        self.startup_mutating = true;
        self.startup_tasks_inflight += 1;
        self.sync_startup_tasks_busy();
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::ServiceLiveUpdated(Err(format!("Service worker panic: {}", msg))),
            move |tx| {
                let _g = crate::executor::engine::mutation_guard();
                let res = match backend.get_service_start_type(&service_name) {
                    None => Err(format!(
                        "Service '{}' not found or inaccessible.",
                        service_name
                    )),
                    Some(prev) => match crate::executor::engine::record_then_change(
                    StateLedger::new(&ledger_path).ok().as_ref(),
                    &format!("service_{}", service_name),
                    &format!("ServiceState:{}", service_name),
                    &prev.to_string(),
                    &start_type.to_string(),
                    || backend.set_service_start_type(&service_name, start_type),
                ) {
                        Ok(()) => {
                            Ok(format!(
                                "Service '{}' start mode set to {}.",
                                service_name, start_type
                            ))
                        }
                        Err(e) => Err(format!("Service '{}' error: {}", service_name, e)),
                    },
                };
                let _ = tx.send(WorkerEvent::ServiceLiveUpdated(res));
            },
        );
    }

    /// Export setup-safe catalog tweaks and OOBE/TPM bypasses into `autounattend.xml` alongside profile storage.
    pub fn export_autounattend_xml(&mut self) {
        let selected_refs: Vec<&TweakDefinition> = if self.selected_tweaks.is_empty() {
            self.tweaks
                .iter()
                .filter(|t| t.unattend_safe && !t.is_expert() && t.valuation.stability_risk < RiskLevel::High)
                .collect()
        } else {
            self.tweaks
                .iter()
                .filter(|t| self.selected_tweaks.contains(&t.id) && t.unattend_safe)
                .collect()
        };

        // Windows settings the user changed, as far as they are safe for Setup.
        let settings = crate::executor::wintune_engine::unattend_tweaks(
            crate::core::wintune_catalog::catalog(),
            &self.changed_wintune_values(),
        );
        let mut selected_refs = selected_refs;
        selected_refs.extend(settings.iter());
        let xml = generate_autounattend_xml(&self.unattend_opts, &selected_refs);
        let dest = self.profile_path.with_file_name("autounattend.xml");
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&dest, &xml) {
            Ok(()) => {
                let disp = dest.display().to_string();
                self.unattend_last_export = Some(disp.clone());
                self.set_status_spec(StatusMessageSpec::UnattendExported {
                    bytes: xml.len(),
                    path: disp,
                });
            }
            Err(e) => {
                self.set_status_spec(StatusMessageSpec::UnattendExportFailed(e.to_string()));
            }
        }
    }

    /// Clear staged AppX bloat removal selection.
    pub fn deselect_all_appx(&mut self) {
        self.selected_appx.clear();
    }

    /// Clear staged WinGet package selection.
    pub fn deselect_all_winget(&mut self) {
        self.selected_winget.clear();
    }

    /// Reset captured latency benchmark snapshots cleanly.
    pub fn reset_latency_benchmark(&mut self) {
        self.latency_before = None;
        self.latency_after = None;
        self.latest_latency_bench = None;
    }

    /// Clear search input and category filter in Advanced Matrix.
    pub fn clear_advanced_filters(&mut self) {
        self.search_edit = TextEdit::default();
        self.search_query.clear();
        self.last_synced_search.clear();
        self.selected_category = None;
    }

    /// Apply a quick configuration preset for `autounattend.xml` export.
    pub fn apply_unattend_preset(&mut self, preset: &str) {
        match preset {
            "minimal" => {
                self.unattend_opts.bypass_tpm_ram_requirements = true;
                self.unattend_opts.bypass_msa_oobe = true;
                self.unattend_opts.skip_oobe_privacy_screens = false;
                self.unattend_opts.include_selected_tweaks = false;
                self.unattend_opts.auto_timezone_utc = false;
            }
            "privacy" => {
                self.unattend_opts.bypass_tpm_ram_requirements = true;
                self.unattend_opts.bypass_msa_oobe = true;
                self.unattend_opts.skip_oobe_privacy_screens = true;
                self.unattend_opts.include_selected_tweaks = true;
                self.unattend_opts.auto_timezone_utc = false;
            }
            "gaming" => {
                self.unattend_opts.bypass_tpm_ram_requirements = true;
                self.unattend_opts.bypass_msa_oobe = true;
                self.unattend_opts.skip_oobe_privacy_screens = true;
                self.unattend_opts.include_selected_tweaks = true;
                self.unattend_opts.auto_timezone_utc = true;
            }
            _ => {}
        }
    }

    // ── v1.4 Game Prerequisites & Automation Methods ──────────────────────────

    /// Detect gaming runtimes on a worker via the backend (v1.6.1: UI thread).
    pub fn scan_game_prereqs(&mut self) {
        if self.is_prereqs_scanning {
            return;
        }
        self.is_prereqs_scanning = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |_msg| WorkerEvent::PrereqsScanned(Vec::new()),
            move |tx| {
                let _ = tx.send(WorkerEvent::PrereqsScanned(backend.scan_game_prereqs()));
            },
        );
    }

    /// Install one runtime on a worker (v1.6.1 downloaded + installed on the UI thread and
    /// set/cleared the in-flight flag inside the same call).
    pub fn install_game_prereq(&mut self, prereq_id: String) {
        self.install_prereqs(vec![prereq_id]);
    }

    /// Install every missing runtime sequentially on one worker.
    pub fn install_all_missing_prereqs(&mut self) {
        let missing: Vec<String> = self.game_prereqs.iter().filter(|p| !p.installed).map(|p| p.id.clone()).collect();
        self.install_prereqs(missing);
    }

    fn install_prereqs(&mut self, ids: Vec<String>) {
        if self.prereq_install_in_flight.is_some() || ids.is_empty() {
            return;
        }
        let items: Vec<_> = ids.iter().filter_map(|id| self.game_prereqs.iter().find(|p| &p.id == id).cloned()).collect();
        if items.is_empty() {
            return;
        }
        self.prereq_install_in_flight = Some(items[0].id.clone());
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::PrereqInstalled {
                item: None,
                message: format!("Install worker panic: {msg}"),
                next: None,
            },
            move |tx| {
                let ids: Vec<String> = items.iter().map(|i| i.id.clone()).collect();
                for (i, mut item) in items.into_iter().enumerate() {
                    let message = match backend.install_game_prereq(&mut item) {
                        Ok(m) => m,
                        Err(e) => {
                            // Show the real outcome on the row (it used to stay "Missing").
                            let msg = format!("Install failed for {}: {e}", item.name);
                            item.state = crate::tools::game_prereqs::PrereqInstallState::Failed;
                            item.status_message = msg.clone();
                            msg
                        }
                    };
                    let _ = tx.send(WorkerEvent::PrereqInstalled {
                        item: Some(Box::new(item)),
                        message,
                        next: ids.get(i + 1).cloned(),
                    });
                }
            },
        );
    }

    /// Reload game profiles with live applied state (worker).
    pub fn refresh_game_profiles(&mut self) {
        if self.game_profile_inflight.is_some() {
            return;
        }
        self.game_profile_inflight = Some(String::new());
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::GameProfilesLoaded { profiles: crate::tools::game_profiles::GameProfile::catalog(), message: Some(format!("worker panic: {msg}")) },
            move |tx| {
                let _ = tx.send(WorkerEvent::GameProfilesLoaded { profiles: backend.list_game_profiles(), message: None });
            },
        );
    }

    /// Apply (or revert, if applied) a game profile on a worker and report the real outcome
    /// (v1.6.1 ignored errors and always showed the success toast).
    pub fn toggle_game_profile(&mut self, id: &str) {
        if self.game_profile_inflight.is_some() || self.is_rolling_back {
            return;
        }
        let Some(profile) = self.game_profiles.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        self.game_profile_inflight = Some(id.to_string());
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        let applied_toast = self.tr_v(crate::core::view_i18n::ViewTextKey::GameProfilesAppliedToast).to_string();
        let reverted_toast = self.tr_v(crate::core::view_i18n::ViewTextKey::GameProfilesRevertedToast).to_string();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::GameProfilesLoaded { profiles: crate::tools::game_profiles::GameProfile::catalog(), message: Some(format!("worker panic: {msg}")) },
            move |tx| {
                let want = !profile.is_applied;
                // Through the ledger engine (C10/A): exact prior value recorded and restored.
                let tweak = profile.as_tweak();
                let res = match StateLedger::new(&ledger_path) {
                    Err(e) => Err(format!("Undo history unavailable, nothing changed: {e}")),
                    Ok(l) if want => crate::executor::engine::apply_tweak_with(&tweak, &l, &*backend)
                        .map(|_| true)
                        .map_err(|e| e.to_string()),
                    Ok(l) => match crate::executor::engine::undo_tweak_with(&tweak.id, &l, &*backend) {
                        Ok(Some(_)) => Ok(false),
                        // Applied by an older version (no ledger entry): fall back to removing it.
                        Ok(None) => backend.set_game_profile(&profile, false),
                        Err(e) => Err(e.to_string()),
                    },
                };
                let message = match res {
                    Ok(true) if want => applied_toast,
                    Ok(false) if !want => reverted_toast,
                    Ok(state) => format!("{}: state is now {}", profile.title, if state { "applied" } else { "not applied" }),
                    Err(e) => format!("{}: {e}", profile.title),
                };
                let _ = tx.send(WorkerEvent::GameProfilesLoaded { profiles: backend.list_game_profiles(), message: Some(message) });
            },
        );
    }

    /// Read overlay settings from the system (worker).
    pub fn refresh_game_overlay(&mut self) {
        if self.overlay_inflight {
            return;
        }
        self.overlay_inflight = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::GameOverlayLoaded { settings: Default::default(), error: Some(format!("worker panic: {msg}")) },
            move |tx| {
                let _ = tx.send(WorkerEvent::GameOverlayLoaded { settings: backend.read_game_overlay(), error: None });
            },
        );
    }

    /// Change one overlay setting on a worker (v1.6.1's Game Bar toggle never touched Windows).
    pub fn set_game_overlay_async(&mut self, setting: crate::tools::game_overlay::OverlaySetting, value: bool) {
        if self.overlay_inflight || self.is_rolling_back {
            return;
        }
        self.overlay_inflight = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::GameOverlayLoaded { settings: Default::default(), error: Some(format!("worker panic: {msg}")) },
            move |tx| {
                let ev = match backend.set_game_overlay(setting, value) {
                    Ok(settings) => WorkerEvent::GameOverlayLoaded { settings, error: None },
                    Err(e) => WorkerEvent::GameOverlayLoaded { settings: backend.read_game_overlay(), error: Some(e) },
                };
                let _ = tx.send(ev);
            },
        );
    }

    /// Run the health assessment on a worker thread via the backend (v1.6.1 ran it on the UI thread).
    pub fn refresh_system_health(&mut self) {
        if self.is_assessing_health {
            return;
        }
        self.is_assessing_health = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            WorkerEvent::HealthAssessFailed,
            move |tx| {
                let _ = tx.send(WorkerEvent::HealthAssessed(backend.assess_system_health()));
            },
        );
    }

    /// Reload scheduled maintenance task status on a worker thread via the backend.
    pub fn refresh_maintenance_tasks(&mut self) {
        if self.maintenance_inflight {
            return;
        }
        self.maintenance_inflight = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::MaintenanceTasksLoaded { tasks: Vec::new(), error: Some(format!("worker panic: {msg}")) },
            move |tx| {
                let _ = tx.send(WorkerEvent::MaintenanceTasksLoaded { tasks: backend.list_maintenance_tasks(), error: None });
            },
        );
    }

    /// Install or remove a scheduled maintenance task (worker thread, via the backend).
    pub fn toggle_maintenance_task(&mut self, kind: crate::tools::automation::MaintenanceTaskKind) {
        if self.maintenance_inflight {
            return;
        }
        let installed = self.maintenance_tasks.iter().any(|t| t.kind == kind && t.is_installed);
        self.maintenance_inflight = true;
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::MaintenanceTasksLoaded { tasks: Vec::new(), error: Some(format!("worker panic: {msg}")) },
            move |tx| {
                use crate::tools::automation::MaintenanceTaskKind;
                // The old memory task of 1.x is removed through the undo history (its XML is
                // recorded, so undo registers it again exactly as it was).
                let error = if installed && kind == MaintenanceTaskKind::DailyMemoryPurge {
                    let ledger = StateLedger::new(&ledger_path).ok();
                    crate::tools::automation::remove_maintenance_task_recorded(&*backend, ledger.as_ref(), kind).err()
                } else {
                    backend.set_maintenance_task(kind, !installed).err()
                };
                let _ = tx.send(WorkerEvent::MaintenanceTasksLoaded { tasks: backend.list_maintenance_tasks(), error });
            },
        );
    }

    pub fn generate_auto_tune_plan(&mut self, profile: crate::tools::automation::AutoTuneProfile) {
        self.selected_auto_tune_profile = profile;
        let plan = self.preset_plan(profile);
        self.auto_tune_plan = Some(plan);
        if let Some(ref w) = self.waker {
            w();
        }
    }

    pub fn assess_system_health(&mut self) {
        self.refresh_system_health();
    }

    pub fn execute_auto_tune_profile(
        &mut self,
        profile: crate::tools::automation::AutoTuneProfile,
    ) {
        if self.is_running_automation {
            return;
        }
        self.is_running_automation = true;
        let mut plan = self.preset_plan(profile);
        let skipped = self.drop_instant_skips(&mut plan.recommended_tweak_ids);
        let tweaks = self.tweaks.clone();
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();

        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::AutoTuneCompleted(Err(format!("Auto-Tune worker panic: {}", msg))),
            move |tx| {
                let start = std::time::Instant::now();
                let mut applied = 0;
                let mut failures = Vec::new();
                if let Err(e) = backend.ensure_preflight_restore_point("WinBlast Pre-Optimization Checkpoint") {
                    tracing::warn!("restore point before Auto-Tune: {e}");
                }
                match crate::backup::state_ledger::StateLedger::new(&ledger_path) {
                    Ok(ledger) => {
                        for tweak in plan.recommended_tweak_ids.iter().filter_map(|id| tweaks.iter().find(|t| &t.id == id)) {
                            match crate::executor::engine::apply_tweak_with(tweak, &ledger, &*backend) {
                                Ok(_) => applied += 1,
                                Err(e) => {
                                    tracing::warn!("Auto-Tune: {}: {e}", tweak.id);
                                    failures.push(format!("{}: {e}", tweak.title));
                                }
                            }
                        }
                    }
                    // Without the undo history nothing is changed.
                    Err(e) => failures.push(e.to_string()),
                }
                let changed: Vec<_> =
                    tweaks.iter().filter(|t| plan.recommended_tweak_ids.contains(&t.id)).collect();
                let outcome = crate::executor::live_effect::refresh(&changed, &*backend);
                let duration_ms = start.elapsed().as_millis() as u64;
                let res = crate::tools::automation::AutoTuneResult {
                    profile,
                    tweaks_applied: applied,
                    tweaks_failed: failures.len(),
                    duration_ms,
                    message: failures.join("\n"),
                };
                let _ = tx.send(WorkerEvent::AutoTuneCompleted(Ok(res)));
                let _ = tx.send(WorkerEvent::LiveRefreshed {
                    ids: plan.recommended_tweak_ids,
                    outcome,
                    skipped,
                });
            },
        );
    }

    /// "Clean RAM": the ticked areas, measured before and after, on a worker thread (the old
    /// "Trim memory" button and its PowerShell trim of every working set are gone).
    pub fn clean_ram(&mut self) {
        let areas = self.ram_settings.selected();
        self.run_ram_clean(areas, crate::tools::ram_cleaner::WorkingSetTarget::All);
    }

    /// "Clean this program": empties only that program's working set.
    pub fn clean_ram_process(&mut self, pid: u32) {
        let Some(Ok(procs)) = &self.ram_processes else { return };
        let Some(p) = procs.iter().find(|p| p.pid == pid) else { return };
        let target = crate::tools::ram_cleaner::WorkingSetTarget::One { pid, exe_path: p.exe_path.clone() };
        self.run_ram_clean(vec![crate::core::ram::MemoryArea::WorkingSet], target);
    }

    fn run_ram_clean(
        &mut self,
        areas: Vec<crate::core::ram::MemoryArea>,
        target: crate::tools::ram_cleaner::WorkingSetTarget,
    ) {
        if self.is_running_automation {
            return;
        }
        self.is_running_automation = true;
        let backend = Arc::clone(&self.backend);
        let excluded = self.ram_settings.excluded.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| {
                WorkerEvent::RamCleaned(crate::core::ram::CleanReport {
                    error: Some(format!("worker stopped: {msg}")),
                    ..Default::default()
                })
            },
            move |tx| {
                let report = crate::tools::ram_cleaner::run_clean(&*backend, &areas, &target, &excluded, false);
                let _ = tx.send(WorkerEvent::RamCleaned(report));
            },
        );
    }

    /// Read the program list, the window in front and the memory lists (read-only).
    pub fn refresh_ram_processes(&mut self) {
        if self.ram_procs_loading {
            return;
        }
        self.ram_procs_loading = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::RamProcessesLoaded {
                procs: Err(format!("worker stopped: {msg}")),
                foreground: None,
                snapshot: Default::default(),
            },
            move |tx| {
                let _ = tx.send(WorkerEvent::RamProcessesLoaded {
                    procs: backend.ram_processes(),
                    foreground: backend.ram_foreground_pid(),
                    snapshot: backend.ram_snapshot(),
                });
            },
        );
    }

    /// Read the facts for the memory checks (read-only; WMI can take a moment).
    pub fn refresh_ram_facts(&mut self) {
        if self.ram_facts_loading {
            return;
        }
        self.ram_facts_loading = true;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |_| WorkerEvent::RamFactsLoaded(Default::default()),
            move |tx| {
                let _ = tx.send(WorkerEvent::RamFactsLoaded(backend.ram_facts()));
            },
        );
    }

    pub fn set_ram_area(&mut self, area: crate::core::ram::MemoryArea, on: bool) {
        self.ram_settings.set_selected(area, on);
    }

    /// Exclude or include again a program of the list, by its full path.
    pub fn set_ram_excluded(&mut self, pid: u32, on: bool) {
        let Some(Ok(procs)) = &self.ram_processes else { return };
        let Some(path) = procs.iter().find(|p| p.pid == pid).and_then(|p| p.exe_path.clone()) else { return };
        self.ram_settings.set_excluded(&path, on);
    }

    /// Automatic mode on or off. Switching it on also removes the old daily memory task of
    /// WinBlast 1.x (through the undo history), which it replaces.
    pub fn set_ram_auto(&mut self, on: bool) {
        self.ram_settings.auto = on;
        self.ram_auto_state = None;
        self.ram_auto_checked_secs = None;
        if !on {
            return;
        }
        let backend = Arc::clone(&self.backend);
        let ledger_path = self.ledger_path.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::RamOldTaskRemoved(Err(format!("worker stopped: {msg}"))),
            move |tx| {
                let ledger = StateLedger::new(&ledger_path).ok();
                let res = crate::tools::automation::remove_maintenance_task_recorded(
                    &*backend,
                    ledger.as_ref(),
                    crate::tools::automation::MaintenanceTaskKind::DailyMemoryPurge,
                );
                let _ = tx.send(WorkerEvent::RamOldTaskRemoved(res));
            },
        );
    }

    pub fn set_ram_auto_limit_mb(&mut self, mb: u32) {
        self.ram_settings.auto_limit_mb = mb;
        self.ram_settings = std::mem::take(&mut self.ram_settings).sanitized();
    }

    pub fn set_ram_auto_limit_pct(&mut self, pct: u8) {
        self.ram_settings.auto_limit_pct = pct;
        self.ram_settings = std::mem::take(&mut self.ram_settings).sanitized();
    }

    /// Automatic mode, called every UI tick (also in the background): only compares times here;
    /// every [`crate::core::ram::AUTO_CHECK_SECS`] a worker reads memory, decides and cleans.
    pub fn ram_auto_tick(&mut self) {
        if !self.ram_settings.auto || self.ram_auto_inflight || self.is_running_automation {
            return;
        }
        let now = self.ram_clock.elapsed().as_secs();
        if self.ram_auto_checked_secs.is_some_and(|t| now.saturating_sub(t) < crate::core::ram::AUTO_CHECK_SECS) {
            return;
        }
        self.ram_auto_checked_secs = Some(now);
        self.ram_auto_inflight = true;
        let backend = Arc::clone(&self.backend);
        let cfg = self.ram_settings.clone();
        let last = self.ram_auto_cleaned_secs;
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::RamAutoChecked {
                decision: crate::core::ram::AutoDecision::NotMeasured,
                report: Some(crate::core::ram::CleanReport {
                    automatic: true,
                    error: Some(format!("worker stopped: {msg}")),
                    ..Default::default()
                }),
                snapshot: Default::default(),
            },
            move |tx| {
                let (decision, report, snapshot) = ram_auto_step(&*backend, &cfg, now, last);
                let _ = tx.send(WorkerEvent::RamAutoChecked { decision, report, snapshot });
            },
        );
    }
}

/// One reading of the automatic mode: decide on available memory first (cheap), and only when
/// it is low look whether an excluded program runs; then clean the ticked areas.
pub fn ram_auto_step(
    backend: &dyn SystemBackend,
    cfg: &crate::core::ram::RamSettings,
    now_secs: u64,
    last_clean_secs: Option<u64>,
) -> (crate::core::ram::AutoDecision, Option<crate::core::ram::CleanReport>, crate::core::ram::MemorySnapshot) {
    use crate::core::ram::{auto_decide, running_excluded, AutoDecision, AutoInput};
    let snapshot = backend.ram_snapshot();
    let input = AutoInput { now_secs, last_clean_secs, available: snapshot.available, total: snapshot.total, excluded_running: None };
    let mut decision = auto_decide(cfg, &input);
    if matches!(decision, AutoDecision::Run(_)) && !cfg.excluded.is_empty() {
        decision = match backend.ram_processes() {
            Ok(procs) => {
                let running = running_excluded(&procs, &cfg.excluded).map(|p| p.name.clone());
                auto_decide(cfg, &AutoInput { excluded_running: running.as_deref(), ..input })
            }
            // Whether an excluded program runs is unknown: nothing is cleaned on a guess.
            Err(_) => AutoDecision::NotMeasured,
        };
    }
    let report = match &decision {
        AutoDecision::Run(areas) => Some(crate::tools::ram_cleaner::run_clean(
            backend,
            areas,
            &crate::tools::ram_cleaner::WorkingSetTarget::All,
            &cfg.excluded,
            true,
        )),
        _ => None,
    };
    (decision, report, snapshot)
}

#[cfg(test)]
mod ram_auto_tests {
    use super::ram_auto_step;
    use crate::backend::SandboxEnv;
    use crate::core::ram::{AutoDecision, MemoryArea, RamSettings};

    fn cfg() -> RamSettings {
        let mut c = RamSettings { auto: true, ..Default::default() };
        c.set_selected(MemoryArea::WorkingSet, true);
        c
    }

    #[test]
    fn low_memory_cleans_the_ticked_areas_but_never_working_sets() {
        let env = SandboxEnv::new();
        // 8 GB: the limit is 10 % (819 MB), which is lower than 1 GB.
        env.state_write().ram.available = 500 << 20;
        let (d, report, _) = ram_auto_step(&env, &cfg(), 1000, None);
        assert_eq!(d, AutoDecision::Run(vec![MemoryArea::StandbyLowPriority, MemoryArea::StandbyList]));
        let r = report.unwrap();
        assert!(r.automatic && r.after.available > r.before.available);
        assert!(env.state_read().ram.trimmed.is_empty(), "no working set is trimmed automatically");
    }

    #[test]
    fn enough_memory_spacing_and_pause() {
        let env = SandboxEnv::new();
        env.state_write().ram.available = 4 << 30;
        assert_eq!(ram_auto_step(&env, &cfg(), 1000, None).0, AutoDecision::Enough);

        env.state_write().ram.available = 300 << 20;
        let (d, r, _) = ram_auto_step(&env, &cfg(), 1000, Some(1000 - 60));
        assert_eq!(d, AutoDecision::TooSoon { wait_secs: 240 });
        assert!(r.is_none());

        let mut c = cfg();
        let game = env.state_read().ram.processes.iter().find(|p| p.name == "game.exe").unwrap().exe_path.clone().unwrap();
        c.set_excluded(&game, true);
        let (d, r, _) = ram_auto_step(&env, &c, 1000, None);
        assert_eq!(d, AutoDecision::Paused("game.exe".into()));
        assert!(r.is_none());
        assert!(env.state_read().ops.is_empty(), "nothing was cleaned");
    }
}

#[cfg(test)]
mod monitor_restart_tests {
    use super::run_restarting;

    #[test]
    fn a_crashed_monitor_starts_again_and_gives_up_after_the_fourth_crash() {
        let mut runs = 0;
        let end = run_restarting(std::time::Duration::ZERO, || {
            runs += 1;
            assert!(runs > 2, "sensor hiccup");
        });
        assert_eq!((runs, end), (3, None), "two crashes, then a normal end");
        let mut runs = 0;
        let end = run_restarting(std::time::Duration::ZERO, || {
            runs += 1;
            panic!("broken {runs}");
        });
        assert_eq!((runs, end.as_deref()), (4, Some("broken 4")));
    }
}

/// Where the "Prove it" before-measurement is kept: next to the undo history.
fn prove_file(ledger_path: &std::path::Path) -> std::path::PathBuf {
    ledger_path.with_file_name("prove_before.json")
}
