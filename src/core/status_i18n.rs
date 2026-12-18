//! Exhaustive localization for dynamic status messages, WinBlastError strings,
//! structured `ScanDetailKind` payloads, SQLite ledger action tokens, and
//! OneDrive Known Folder Move (KFM) diagnostics across all 8 WinBlast0 languages. The texts are in
//! the language files (`assets/i18n/<code>.toml`); this module names them by section and key.

use crate::core::i18n::{I18n, Language, TextKey};
use crate::core::lang_files;
use crate::core::risk::FeatureInstallState;
use crate::core::tweak_i18n;
use crate::core::model::ScanDetailKind;

/// Preset identifier decoupled from UI state for localized status messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetKey {
    Gaming,
    ProAudio,
    LaptopBattery,
}

/// Typed, language-neutral specification for every status/progress message in `AppState`.
#[derive(Debug, Clone, PartialEq)]
pub enum StatusMessageSpec {
    ScanningStart,
    ScanCompleted(usize),
    ScanFailed(String),
    LanguageChanged(Language),
    InstantUpdating {
        tweak_id: String,
        tweak_title_fallback: String,
        apply: bool,
    },
    InstantCompleted(String),
    InstantFailed {
        tweak_id: String,
        err: String,
    },
    NothingStaged,
    BatchApplying {
        apply_count: usize,
        revert_count: usize,
    },
    BatchCompleted(usize),
    BatchFailed(String),
    StagedCount(usize),
    SelectedCount(usize),
    DeselectedAll,
    NoCleanupSelected,
    ProfileSaved(String),
    ProfileSaveFailed(String),
    ProfileImported {
        imported: usize,
        skipped: usize,
    },
    ProfileImportFailed(String),
    PresetActivated {
        kind: PresetKey,
        count: usize,
    },
    ModeSwitchedInstant,
    ModeSwitchedNormal,
    ChangelogCleared,
    RestorePointCreating,
    RestorePointCreated,
    RestorePointFailed(String),
    RollingBack(i64),
    RollbackCompleted,
    RollbackFailed(String),
    BaselineResetting,
    BaselineResetCompleted,
    BaselineResetFailed(String),
    GpuMsiUpdated,
    GpuMsiFailed(String),
    HagsUpdated(bool),
    HagsFailed(String),
    MpoUpdated(bool),
    MpoFailed(String),
    LatencyBenchmarkRunning,
    LatencyBenchmarkCompleted,
    LatencyBenchmarkFailed(String),
    LatencyBaselineSaved,
    LatencyRunTestFirst,
    CoreParkingRefreshing,
    CoreParkingUnparking,
    CoreParkingUnparked,
    CoreParkingRestoring,
    CoreParkingRestored,
    CoreParkingFailed {
        restoring: bool,
        err: String,
    },
    CoreParkingPanic(String),
    HostsBlocked(usize),
    HostsFailed(String),
    TelemetryServicesNeutralized(usize),
    TelemetryServicesFailed(String),
    DiskScanning,
    DiskScanned {
        count: usize,
        mb: f64,
    },
    DiskScanFailed(String),
    DiskCleaned {
        mb: f64,
        files: usize,
        skipped: usize,
    },
    DiskCleanFailed(String),
    AppxFeatureScanning,
    AppxFeatureScanned {
        appx: usize,
        features: usize,
    },
    AppxFeatureScanFailed(String),
    AppxUninstalled(usize),
    AppxUninstallFailed(String),
    FeatureUpdated {
        name: String,
        enabled: bool,
    },
    FeatureUpdateFailed {
        name: String,
        err: String,
    },
    OneDriveRemoved,
    EdgeRemoved,
    ActionMessage(String),
    WinGetResult {
        installed: usize,
        total: usize,
        err: Option<String>,
    },
    WinGetFailed(String),
    StartupScanning,
    StartupScanned {
        startup: usize,
        tasks: usize,
        services: usize,
    },
    StartupScanFailed(String),
    StartupToggled {
        name: String,
        enable: bool,
    },
    StartupToggleError {
        name: String,
        err: String,
    },
    TaskToggled {
        path: String,
        enable: bool,
    },
    TaskTriggered(String),
    TaskError {
        path: String,
        err: String,
    },
    ServiceCriticalRefused(String),
    ServiceNotFound(String),
    ServiceUpdated {
        name: String,
        mode: u32,
    },
    ServiceError {
        name: String,
        err: String,
    },
    PowerSchemeActivated(String),
    PowerSchemeFailed(String),
    UltimatePowerActive(String),
    PowerPlanError(String),
    HibernationUpdated(bool),
    HibernationFailed(String),
    UsbPowerUpdated {
        hubs: usize,
        power_saving: bool,
    },
    UsbPowerFailed(String),
    ExplorerRestartedOk,
    ExplorerRestartError(String),
    UnattendExported {
        bytes: usize,
        path: String,
    },
    UnattendExportFailed(String),
    WorkerPanic(String),
    LedgerError(String),
    Raw(String),
}

/// Language-file sections of this module.
pub const STATUS: &str = "status";
pub const DETAIL: &str = "scan_detail";
pub const START_MODE: &str = "service_start_mode";
pub const FEATURE_STATE: &str = "feature_state";
pub const TASK_STATE: &str = "task_state";
pub const LEDGER_ACTION: &str = "ledger_action";
pub const ERROR_PREFIX: &str = "error_prefix";
pub const ERROR_TEXT: &str = "error_text";

/// A text in the language files: section and key.
#[derive(Debug, Clone, Copy)]
struct K(&'static str, &'static str);

/// Text of `k` in `lang` (English if the language lacks it; the key if English lacks it too).
#[inline]
fn pick(lang: Language, k: K) -> &'static str {
    lang_files::text(lang, k.0, k.1).unwrap_or(k.1)
}

#[inline]
fn fmt1(lang: Language, table: K, a: impl std::fmt::Display) -> String {
    pick(lang, table).replacen("{}", &a.to_string(), 1)
}

#[inline]
fn fmt2(
    lang: Language,
    table: K,
    a: impl std::fmt::Display,
    b: impl std::fmt::Display,
) -> String {
    let s = pick(lang, table).replacen("{}", &a.to_string(), 1);
    s.replacen("{}", &b.to_string(), 1)
}

#[inline]
fn fmt3(
    lang: Language,
    table: K,
    a: impl std::fmt::Display,
    b: impl std::fmt::Display,
    c: impl std::fmt::Display,
) -> String {
    let s = pick(lang, table).replacen("{}", &a.to_string(), 1);
    let s = s.replacen("{}", &b.to_string(), 1);
    s.replacen("{}", &c.to_string(), 1)
}

const STATIC_NOTHING_STAGED: K = K(STATUS, "NothingStaged");

const STATIC_DESELECTED_ALL: K = K(STATUS, "DeselectedAll");

const STATIC_NO_CLEANUP_SELECTED: K = K(STATUS, "NoCleanupSelected");

const STATIC_MODE_INSTANT: K = K(STATUS, "ModeInstant");

const STATIC_MODE_NORMAL: K = K(STATUS, "ModeNormal");

const STATIC_CHANGELOG_CLEARED: K = K(STATUS, "ChangelogCleared");

const STATIC_RESTORE_CREATING: K = K(STATUS, "RestoreCreating");

const STATIC_RESTORE_CREATED: K = K(STATUS, "RestoreCreated");

const STATIC_ROLLBACK_COMPLETED: K = K(STATUS, "RollbackCompleted");

const STATIC_BASELINE_RESETTING: K = K(STATUS, "BaselineResetting");

const STATIC_BASELINE_RESET_OK: K = K(STATUS, "BaselineResetOk");

const STATIC_GPU_MSI_OK: K = K(STATUS, "GpuMsiOk");

const STATIC_LATENCY_RUNNING: K = K(STATUS, "LatencyRunning");

const STATIC_LATENCY_DONE: K = K(STATUS, "LatencyDone");

const STATIC_LATENCY_BASELINE_SAVED: K = K(STATUS, "LatencyBaselineSaved");

const STATIC_LATENCY_RUN_FIRST: K = K(STATUS, "LatencyRunFirst");

const STATIC_PARKING_REFRESHING: K = K(STATUS, "ParkingRefreshing");

const STATIC_PARKING_UNPARKING: K = K(STATUS, "ParkingUnparking");

const STATIC_PARKING_UNPARKED: K = K(STATUS, "ParkingUnparked");

const STATIC_PARKING_RESTORING: K = K(STATUS, "ParkingRestoring");

const STATIC_PARKING_RESTORED: K = K(STATUS, "ParkingRestored");

const STATIC_DISK_SCANNING: K = K(STATUS, "DiskScanning");

const STATIC_APPX_SCANNING: K = K(STATUS, "AppxScanning");

const STATIC_STARTUP_SCANNING: K = K(STATUS, "StartupScanning");

const STATIC_ONEDRIVE_REMOVED: K = K(STATUS, "OnedriveRemoved");

const STATIC_EDGE_REMOVED: K = K(STATUS, "EdgeRemoved");

const STATIC_EXPLORER_RESTARTED: K = K(STATUS, "ExplorerRestarted");

/// Localize a [`StatusMessageSpec`] into a complete UI status string for `lang`.
pub fn localize_status(lang: Language, spec: &StatusMessageSpec) -> String {
    match spec {
        StatusMessageSpec::ScanningStart => {
            I18n::translate(lang, TextKey::StatusScanningStart).to_string()
        }
        StatusMessageSpec::ScanCompleted(n) => fmt1(
            lang,
            K(STATUS, "ScanCompleted"),
            n,
        ),
        StatusMessageSpec::ScanFailed(err) => fmt1(
            lang,
            K(STATUS, "ScanFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::LanguageChanged(target) => fmt1(
            lang,
            K(STATUS, "LanguageChanged"),
            target.label(),
        ),
        StatusMessageSpec::InstantUpdating {
            tweak_id,
            tweak_title_fallback,
            apply,
        } => {
            let title = tweak_i18n::localize_tweak(lang, tweak_id)
                .map(|l| l.title)
                .unwrap_or(tweak_title_fallback.as_str());
            if *apply {
                fmt1(
                    lang,
                    K(STATUS, "InstantApplying"),
                    title,
                )
            } else {
                fmt1(
                    lang,
                    K(STATUS, "InstantReverting"),
                    title,
                )
            }
        }
        StatusMessageSpec::InstantCompleted(tweak_id) => {
            let display = if lang == Language::English {
                tweak_id.as_str()
            } else {
                tweak_i18n::localize_tweak(lang, tweak_id)
                    .map(|l| l.title)
                    .unwrap_or(tweak_id.as_str())
            };
            fmt1(
                lang,
                K(STATUS, "InstantCompleted"),
                display,
            )
        }
        StatusMessageSpec::InstantFailed { tweak_id, err } => fmt2(
            lang,
            K(STATUS, "InstantFailed"),
            tweak_id,
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::NothingStaged => pick(lang, STATIC_NOTHING_STAGED).to_string(),
        StatusMessageSpec::BatchApplying {
            apply_count,
            revert_count,
        } => fmt2(
            lang,
            K(STATUS, "BatchApplying"),
            apply_count,
            revert_count,
        ),
        StatusMessageSpec::BatchCompleted(count) => fmt1(
            lang,
            K(STATUS, "BatchCompleted"),
            count,
        ),
        StatusMessageSpec::BatchFailed(err) => fmt1(
            lang,
            K(STATUS, "BatchFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::StagedCount(n) => fmt1(
            lang,
            K(STATUS, "StagedCount"),
            n,
        ),
        StatusMessageSpec::SelectedCount(n) => fmt1(
            lang,
            K(STATUS, "SelectedCount"),
            n,
        ),
        StatusMessageSpec::DeselectedAll => pick(lang, STATIC_DESELECTED_ALL).to_string(),
        StatusMessageSpec::NoCleanupSelected => {
            pick(lang, STATIC_NO_CLEANUP_SELECTED).to_string()
        }
        StatusMessageSpec::ProfileSaved(path) => fmt1(
            lang,
            K(STATUS, "ProfileSaved"),
            path,
        ),
        StatusMessageSpec::ProfileSaveFailed(err) => fmt1(
            lang,
            K(STATUS, "ProfileSaveFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::ProfileImported { imported, skipped } => {
            if *skipped > 0 {
                fmt2(
                    lang,
                    K(STATUS, "ProfileImportedSkipped"),
                    imported,
                    skipped,
                )
            } else {
                fmt1(
                    lang,
                    K(STATUS, "ProfileImported"),
                    imported,
                )
            }
        }
        StatusMessageSpec::ProfileImportFailed(err) => fmt1(
            lang,
            K(STATUS, "ProfileImportFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::PresetActivated { kind, count } => match kind {
            PresetKey::Gaming => fmt1(
                lang,
                K(STATUS, "PresetGaming"),
                count,
            ),
            PresetKey::ProAudio => fmt1(
                lang,
                K(STATUS, "PresetProAudio"),
                count,
            ),
            PresetKey::LaptopBattery => fmt1(
                lang,
                K(STATUS, "PresetLaptopBattery"),
                count,
            ),
        },
        StatusMessageSpec::ModeSwitchedInstant => pick(lang, STATIC_MODE_INSTANT).to_string(),
        StatusMessageSpec::ModeSwitchedNormal => pick(lang, STATIC_MODE_NORMAL).to_string(),
        StatusMessageSpec::ChangelogCleared => pick(lang, STATIC_CHANGELOG_CLEARED).to_string(),
        StatusMessageSpec::RestorePointCreating => pick(lang, STATIC_RESTORE_CREATING).to_string(),
        StatusMessageSpec::RestorePointCreated => pick(lang, STATIC_RESTORE_CREATED).to_string(),
        StatusMessageSpec::RestorePointFailed(err) => fmt1(
            lang,
            K(STATUS, "RestorePointFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::RollingBack(id) => fmt1(
            lang,
            K(STATUS, "RollingBack"),
            id,
        ),
        StatusMessageSpec::RollbackCompleted => pick(lang, STATIC_ROLLBACK_COMPLETED).to_string(),
        StatusMessageSpec::RollbackFailed(err) => fmt1(
            lang,
            K(STATUS, "RollbackFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::BaselineResetting => pick(lang, STATIC_BASELINE_RESETTING).to_string(),
        StatusMessageSpec::BaselineResetCompleted => {
            pick(lang, STATIC_BASELINE_RESET_OK).to_string()
        }
        StatusMessageSpec::BaselineResetFailed(err) => fmt1(
            lang,
            K(STATUS, "BaselineResetFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::GpuMsiUpdated => pick(lang, STATIC_GPU_MSI_OK).to_string(),
        StatusMessageSpec::GpuMsiFailed(err) => fmt1(
            lang,
            K(STATUS, "GpuMsiFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::HagsUpdated(enabled) => {
            if *enabled {
                pick(
                    lang,
                    K(STATUS, "HagsEnabled"),
                )
                .to_string()
            } else {
                pick(
                    lang,
                    K(STATUS, "HagsDisabled"),
                )
                .to_string()
            }
        }
        StatusMessageSpec::HagsFailed(err) => fmt1(
            lang,
            K(STATUS, "HagsFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::MpoUpdated(disabled) => {
            if *disabled {
                pick(
                    lang,
                    K(STATUS, "MpoDisabled"),
                )
                .to_string()
            } else {
                pick(
                    lang,
                    K(STATUS, "MpoEnabled"),
                )
                .to_string()
            }
        }
        StatusMessageSpec::MpoFailed(err) => fmt1(
            lang,
            K(STATUS, "MpoFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::LatencyBenchmarkRunning => {
            pick(lang, STATIC_LATENCY_RUNNING).to_string()
        }
        StatusMessageSpec::LatencyBenchmarkCompleted => {
            pick(lang, STATIC_LATENCY_DONE).to_string()
        }
        StatusMessageSpec::LatencyBenchmarkFailed(err) => fmt1(
            lang,
            K(STATUS, "LatencyBenchmarkFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::LatencyBaselineSaved => {
            pick(lang, STATIC_LATENCY_BASELINE_SAVED).to_string()
        }
        StatusMessageSpec::LatencyRunTestFirst => pick(lang, STATIC_LATENCY_RUN_FIRST).to_string(),
        StatusMessageSpec::CoreParkingRefreshing => {
            pick(lang, STATIC_PARKING_REFRESHING).to_string()
        }
        StatusMessageSpec::CoreParkingUnparking => {
            pick(lang, STATIC_PARKING_UNPARKING).to_string()
        }
        StatusMessageSpec::CoreParkingUnparked => pick(lang, STATIC_PARKING_UNPARKED).to_string(),
        StatusMessageSpec::CoreParkingRestoring => {
            pick(lang, STATIC_PARKING_RESTORING).to_string()
        }
        StatusMessageSpec::CoreParkingRestored => pick(lang, STATIC_PARKING_RESTORED).to_string(),
        StatusMessageSpec::CoreParkingFailed { restoring, err } => {
            let e = localize_error_text(lang, err);
            if *restoring {
                fmt1(
                    lang,
                    K(STATUS, "CoreParkingRestoreFailed"),
                    e,
                )
            } else {
                fmt1(
                    lang,
                    K(STATUS, "CoreParkingUnparkFailed"),
                    e,
                )
            }
        }
        StatusMessageSpec::CoreParkingPanic(err) => fmt1(
            lang,
            K(STATUS, "CoreParkingPanic"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::HostsBlocked(count) => fmt1(
            lang,
            K(STATUS, "HostsBlocked"),
            count,
        ),
        StatusMessageSpec::HostsFailed(err) => fmt1(
            lang,
            K(STATUS, "HostsFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::TelemetryServicesNeutralized(count) => fmt1(
            lang,
            K(STATUS, "TelemetryServicesNeutralized"),
            count,
        ),
        StatusMessageSpec::TelemetryServicesFailed(err) => fmt1(
            lang,
            K(STATUS, "TelemetryServicesFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::DiskScanning => pick(lang, STATIC_DISK_SCANNING).to_string(),
        StatusMessageSpec::DiskScanned { count, mb } => fmt2(
            lang,
            K(STATUS, "DiskScanned"),
            count,
            format!("{:.1}", mb),
        ),
        StatusMessageSpec::DiskScanFailed(err) => fmt1(
            lang,
            K(STATUS, "DiskScanFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::DiskCleaned { mb, files, skipped } => fmt3(
            lang,
            K(STATUS, "DiskCleaned"),
            // Note: EN expects `{mb} MB across {files} files`, TR/DE/FR/ES/RU/ZH/JA order:
            // Let's keep placeholder order identical (mb, files, skipped) so fmt3 matches all 8!
            format!("{:.1}", mb),
            files,
            skipped,
        )
        // Fix argument order note above: let's make sure TR/DE/FR/ES/RU/ZH/JA match (mb, files, skipped)!
        .replace("__DUMMY__", ""),
        StatusMessageSpec::DiskCleanFailed(err) => fmt1(
            lang,
            K(STATUS, "DiskCleanFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::AppxFeatureScanning => pick(lang, STATIC_APPX_SCANNING).to_string(),
        StatusMessageSpec::AppxFeatureScanned { appx, features } => fmt2(
            lang,
            K(STATUS, "AppxFeatureScanned"),
            appx,
            features,
        ),
        StatusMessageSpec::AppxFeatureScanFailed(err) => fmt1(
            lang,
            K(STATUS, "AppxFeatureScanFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::AppxUninstalled(n) => fmt1(
            lang,
            K(STATUS, "AppxUninstalled"),
            n,
        ),
        StatusMessageSpec::AppxUninstallFailed(err) => fmt1(
            lang,
            K(STATUS, "AppxUninstallFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::FeatureUpdated { name, enabled } => {
            let disp = if lang == Language::English {
                name.as_str()
            } else {
                tweak_i18n::localize_optional_feature(lang, name)
                    .map(|(d, _)| d)
                    .unwrap_or(name.as_str())
            };
            let state_str = localize_feature_install_state(
                lang,
                if *enabled {
                    FeatureInstallState::Enabled
                } else {
                    FeatureInstallState::Disabled
                },
            );
            fmt2(
                lang,
                K(STATUS, "FeatureUpdated"),
                disp,
                state_str,
            )
        }
        StatusMessageSpec::FeatureUpdateFailed { name, err } => fmt2(
            lang,
            K(STATUS, "FeatureUpdateFailed"),
            name,
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::OneDriveRemoved => pick(lang, STATIC_ONEDRIVE_REMOVED).to_string(),
        StatusMessageSpec::EdgeRemoved => pick(lang, STATIC_EDGE_REMOVED).to_string(),
        StatusMessageSpec::ActionMessage(msg) => localize_error_text(lang, msg),
        StatusMessageSpec::WinGetResult {
            installed,
            total,
            err,
        } => match err {
            None => fmt1(
                lang,
                K(STATUS, "WinGetInstalled"),
                installed,
            ),
            Some(e) => fmt3(
                lang,
                K(STATUS, "WinGetPartial"),
                installed,
                total,
                localize_error_text(lang, e),
            ),
        },
        StatusMessageSpec::WinGetFailed(err) => fmt1(
            lang,
            K(STATUS, "WinGetFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::StartupScanning => pick(lang, STATIC_STARTUP_SCANNING).to_string(),
        StatusMessageSpec::StartupScanned {
            startup,
            tasks,
            services,
        } => fmt3(
            lang,
            K(STATUS, "StartupScanned"),
            startup,
            tasks,
            services,
        ),
        StatusMessageSpec::StartupScanFailed(err) => fmt1(
            lang,
            K(STATUS, "StartupScanFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::StartupToggled { name, enable } => {
            if *enable {
                fmt1(
                    lang,
                    K(STATUS, "StartupEnabled"),
                    name,
                )
            } else {
                fmt1(
                    lang,
                    K(STATUS, "StartupDisabled"),
                    name,
                )
            }
        }
        StatusMessageSpec::StartupToggleError { name, err } => fmt2(
            lang,
            K(STATUS, "StartupToggleError"),
            name,
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::TaskToggled { path, enable } => {
            if *enable {
                fmt1(
                    lang,
                    K(STATUS, "TaskEnabled"),
                    path,
                )
            } else {
                fmt1(
                    lang,
                    K(STATUS, "TaskDisabled"),
                    path,
                )
            }
        }
        StatusMessageSpec::TaskTriggered(path) => fmt1(
            lang,
            K(STATUS, "TaskTriggered"),
            path,
        ),
        StatusMessageSpec::TaskError { path, err } => fmt2(
            lang,
            K(STATUS, "TaskError"),
            path,
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::ServiceCriticalRefused(name) => fmt1(
            lang,
            K(STATUS, "ServiceCriticalRefused"),
            name,
        ),
        StatusMessageSpec::ServiceNotFound(name) => fmt1(
            lang,
            K(STATUS, "ServiceNotFound"),
            name,
        ),
        StatusMessageSpec::ServiceUpdated { name, mode } => fmt2(
            lang,
            K(STATUS, "ServiceUpdated"),
            name,
            localize_service_start_mode(lang, *mode),
        ),
        StatusMessageSpec::ServiceError { name, err } => fmt2(
            lang,
            K(STATUS, "ServiceError"),
            name,
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::PowerSchemeActivated(guid) => fmt1(
            lang,
            K(STATUS, "PowerSchemeActivated"),
            guid,
        ),
        StatusMessageSpec::PowerSchemeFailed(err) => fmt1(
            lang,
            K(STATUS, "PowerSchemeFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::UltimatePowerActive(guid) => fmt1(
            lang,
            K(STATUS, "UltimatePowerActive"),
            guid,
        ),
        StatusMessageSpec::PowerPlanError(err) => fmt1(
            lang,
            K(STATUS, "PowerPlanError"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::HibernationUpdated(enabled) => {
            if *enabled {
                pick(
                    lang,
                    K(STATUS, "HibernationEnabled"),
                )
                .to_string()
            } else {
                pick(
                    lang,
                    K(STATUS, "HibernationDisabled"),
                )
                .to_string()
            }
        }
        StatusMessageSpec::HibernationFailed(err) => fmt1(
            lang,
            K(STATUS, "HibernationFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::UsbPowerUpdated { hubs, power_saving } => {
            let state = I18n::translate(
                lang,
                if *power_saving {
                    TextKey::StateEnabled
                } else {
                    TextKey::StateDisabled
                },
            );
            fmt2(
                lang,
                K(STATUS, "UsbPowerUpdated"),
                hubs,
                state,
            )
        }
        StatusMessageSpec::UsbPowerFailed(err) => fmt1(
            lang,
            K(STATUS, "UsbPowerFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::ExplorerRestartedOk => {
            pick(lang, STATIC_EXPLORER_RESTARTED).to_string()
        }
        StatusMessageSpec::ExplorerRestartError(err) => fmt1(
            lang,
            K(STATUS, "ExplorerRestartError"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::UnattendExported { bytes, path } => fmt2(
            lang,
            K(STATUS, "UnattendExported"),
            bytes,
            path,
        ),
        StatusMessageSpec::UnattendExportFailed(err) => fmt1(
            lang,
            K(STATUS, "UnattendExportFailed"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::WorkerPanic(err) => fmt1(
            lang,
            K(STATUS, "WorkerPanic"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::LedgerError(err) => fmt1(
            lang,
            K(STATUS, "LedgerError"),
            localize_error_text(lang, err),
        ),
        StatusMessageSpec::Raw(raw) => localize_error_text(lang, raw),
    }
}

/// English error prefixes the program writes; their translations are in `[error_prefix]`.
static ERROR_PREFIXES: &[&str] = &[
    "I/O or Registry error:",
    "Hardware/Power error:",
    "Tweak failed:",
    "Elevation required:",
    "Service error:",
    "AppX/Package error:",
    "Scheduled Task error:",
    "PowerShell error:",
    "Rollback unavailable:",
    "Database error:",
    "OS incompatible:",
    "Backup error:",
    "WMI error:",
    "TOML parse error:",
    "Serialization error:",
    "Failed to open ledger:",
    "Failed to read history:",
    "Apply error:",
    "Revert error:",
    "Rollback error:",
    "Restore point error:",
    "MSI configuration error:",
    "Worker panic:",
    "Apply worker panic:",
    "Rollback worker panic:",
    "Baseline reset panic:",
    "Restore point panic:",
    "Ledger error:",
    "Blocked OneDrive uninstall:",
];

const WIN32_ERROR_REPLACEMENT: K = K(ERROR_TEXT, "Win32Error");

const ADMIN_RUN_MSG: K = K(ERROR_TEXT, "AdminRequired");

const KFM_REDIRECT_MSG: K = K(ERROR_TEXT, "KfmRedirect");

const POLICY_LOCKED_LABEL: K = K(ERROR_TEXT, "PolicyLocked");

/// Translate standard `WinBlastError` prefixes, admin notices, and `"Win32 error "` tokens
/// while preserving hex codes, OS error numbers, and file/registry paths verbatim.
pub fn localize_error_text(lang: Language, raw: &str) -> String {
    if lang == Language::English {
        return raw.to_string();
    }
    let mut rest = raw.trim();
    let mut out_prefix = String::new();

    // Iteratively peel nested error prefixes (e.g. "Rollback error: Rollback unavailable: ...")
    loop {
        let mut matched = false;
        for en_prefix in ERROR_PREFIXES {
            if let Some(after) = rest.strip_prefix(en_prefix) {
                out_prefix.push_str(pick(lang, K(ERROR_PREFIX, en_prefix)));
                out_prefix.push(' ');
                rest = after.trim_start();
                matched = true;
                break;
            }
        }
        if !matched {
            break;
        }
    }

    let mut body = if rest.starts_with("WinBlast0 must be run as Administrator") {
        pick(lang, ADMIN_RUN_MSG).to_string()
    } else if rest.contains("Known Folder Move redirects user files")
        || rest.contains("Known Folder Move active")
    {
        rest.replace(
            "Known Folder Move redirects user files",
            pick(lang, KFM_REDIRECT_MSG),
        )
        .replace("Known Folder Move active", pick(lang, KFM_REDIRECT_MSG))
        .replace("Unlink OneDrive folder backup first.", "")
        .trim()
        .to_string()
    } else if rest.eq_ignore_ascii_case("Policy locked") || rest.contains("is policy locked") {
        if let Some(name_part) = rest.strip_prefix("Startup entry '") {
            if let Some((name, _)) = name_part.split_once('\'') {
                format!("'{}' — {}", name, pick(lang, POLICY_LOCKED_LABEL))
            } else {
                pick(lang, POLICY_LOCKED_LABEL).to_string()
            }
        } else {
            pick(lang, POLICY_LOCKED_LABEL).to_string()
        }
    } else {
        rest.to_string()
    };

    if body.contains("Win32 error ") {
        body = body.replace("Win32 error ", pick(lang, WIN32_ERROR_REPLACEMENT));
    }

    if out_prefix.is_empty() {
        body
    } else {
        format!("{}{}", out_prefix, body)
    }
}

/// Localize a Windows service start mode (`0..=4`) across all 8 languages.
pub fn localize_service_start_mode(lang: Language, mode: u32) -> &'static str {
    let table = match mode {
        0 => K(START_MODE, "Boot"),
        1 => K(START_MODE, "System"),
        2 => K(START_MODE, "Automatic"),
        3 => K(START_MODE, "Manual"),
        4 => K(START_MODE, "Disabled"),
        _ => return I18n::translate(lang, TextKey::UnknownLabel),
    };
    pick(lang, table)
}

/// Localize DISM [`FeatureInstallState`] enum variants across all 8 languages.
pub fn localize_feature_install_state(lang: Language, state: FeatureInstallState) -> &'static str {
    let table = match state {
        FeatureInstallState::Enabled => K(FEATURE_STATE, "Enabled"),
        FeatureInstallState::Disabled => K(FEATURE_STATE, "Disabled"),
        FeatureInstallState::EnablePending => K(FEATURE_STATE, "EnablePending"),
        FeatureInstallState::DisablePending => K(FEATURE_STATE, "DisablePending"),
        FeatureInstallState::Removed => K(FEATURE_STATE, "Removed"),
    };
    pick(lang, table)
}

fn localize_task_active_label(lang: Language, active: bool, short: bool) -> &'static str {
    if active {
        if short {
            pick(
                lang,
                K(TASK_STATE, "Active"),
            )
        } else {
            pick(
                lang,
                K(TASK_STATE, "ActiveRunning"),
            )
        }
    } else {
        pick(
            lang,
            K(TASK_STATE, "Disabled"),
        )
    }
}

/// Localize any structured [`ScanDetailKind`] across all 8 languages, falling back to `raw_fallback`.
pub fn localize_scan_detail(
    lang: Language,
    detail_kind: Option<&ScanDetailKind>,
    raw_fallback: &str,
) -> String {
    if lang == Language::English && !raw_fallback.is_empty() {
        return raw_fallback.to_string();
    }
    let Some(kind) = detail_kind else {
        return raw_fallback.to_string();
    };

    match kind {
        ScanDetailKind::NotApplicableBuild { current, min_build } => fmt2(
            lang,
            K(DETAIL, "NotApplicableBuild"),
            current,
            min_build,
        ),
        ScanDetailKind::NotApplicableMaxBuild { current, max_build } => fmt2(
            lang,
            K(DETAIL, "NotApplicableMaxBuild"),
            current,
            max_build,
        ),
        ScanDetailKind::NotApplicableEdition { edition, required } => {
            if required.trim().is_empty() {
                fmt1(
                    lang,
                    K(DETAIL, "NotApplicableEdition"),
                    edition,
                )
            } else {
                fmt2(
                    lang,
                    K(DETAIL, "NotApplicableEditionRequires"),
                    edition,
                    required,
                )
            }
        }
        ScanDetailKind::NotApplicableGpu { vendor } => fmt1(
            lang,
            K(DETAIL, "NotApplicableGpu"),
            vendor,
        ),
        ScanDetailKind::RegStringValue { value } => fmt1(
            lang,
            K(DETAIL, "RegStringValue"),
            value,
        ),
        ScanDetailKind::RegNotConfiguredStock => pick(
            lang,
            K(DETAIL, "RegNotConfiguredStock"),
        )
        .to_string(),
        ScanDetailKind::RegValueRemoved => pick(
            lang,
            K(DETAIL, "RegValueRemoved"),
        )
        .to_string(),
        ScanDetailKind::RegValuePresent => pick(
            lang,
            K(DETAIL, "RegValuePresent"),
        )
        .to_string(),
        ScanDetailKind::SubtreeRemoved => pick(
            lang,
            K(DETAIL, "SubtreeRemoved"),
        )
        .to_string(),
        ScanDetailKind::SubtreePresent => pick(
            lang,
            K(DETAIL, "SubtreePresent"),
        )
        .to_string(),
        ScanDetailKind::BinaryMatch {
            index,
            byte_val,
            mask,
        } => fmt3(
            lang,
            K(DETAIL, "BinaryMatch"),
            index,
            format!("{:02X}", byte_val),
            format!("{:02X}", mask),
        ),
        ScanDetailKind::BinaryTooShort { required, actual } => fmt2(
            lang,
            K(DETAIL, "BinaryTooShort"),
            required,
            actual,
        ),
        ScanDetailKind::BinaryNotConfigured => pick(
            lang,
            K(DETAIL, "BinaryNotConfigured"),
        )
        .to_string(),
        ScanDetailKind::CompositeSet { key, value } => format!("{}={}", key, value),
        ScanDetailKind::CompositeNotSet { key } => fmt1(
            lang,
            K(DETAIL, "CompositeNotSet"),
            key,
        ),
        ScanDetailKind::DynCurrent { current, target } => fmt2(
            lang,
            K(DETAIL, "DynCurrent"),
            current,
            target,
        ),
        ScanDetailKind::DynNotConfigured { target } => fmt1(
            lang,
            K(DETAIL, "DynNotConfigured"),
            target,
        ),
        ScanDetailKind::PowerIndex { ac, dc } => fmt2(
            lang,
            K(DETAIL, "PowerIndex"),
            ac,
            dc,
        ),
        ScanDetailKind::PowerNotExposed { err } => fmt1(
            lang,
            K(DETAIL, "PowerNotExposed"),
            localize_error_text(lang, err),
        ),
        ScanDetailKind::PowerUnavailable { err } => fmt1(
            lang,
            K(DETAIL, "PowerUnavailable"),
            localize_error_text(lang, err),
        ),
        ScanDetailKind::PowerUnavailableHardware => pick(
            lang,
            K(DETAIL, "PowerUnavailableHardware"),
        )
        .to_string(),
        ScanDetailKind::FeatureState { state } => fmt1(
            lang,
            K(DETAIL, "FeatureState"),
            localize_feature_install_state(lang, *state),
        ),
        ScanDetailKind::FeatureNotRegistered => pick(
            lang,
            K(DETAIL, "FeatureNotRegistered"),
        )
        .to_string(),
        ScanDetailKind::FeatureRequiresAdmin => pick(
            lang,
            K(DETAIL, "FeatureRequiresAdmin"),
        )
        .to_string(),
        ScanDetailKind::CompoundOptimized { optimized, total } => fmt2(
            lang,
            K(DETAIL, "CompoundOptimized"),
            optimized,
            total,
        ),
        ScanDetailKind::DwordOptimized { value } => fmt1(
            lang,
            K(DETAIL, "DwordOptimized"),
            value,
        ),
        ScanDetailKind::DwordDefault { value } => fmt1(
            lang,
            K(DETAIL, "DwordDefault"),
            value,
        ),
        ScanDetailKind::DwordCustom { value, expected } => fmt2(
            lang,
            K(DETAIL, "DwordCustom"),
            value,
            expected,
        ),
        ScanDetailKind::DwordDefaultNotConfigured => pick(
            lang,
            K(DETAIL, "DwordDefaultNotConfigured"),
        )
        .to_string(),
        ScanDetailKind::DwordNotConfigured {
            default_val,
            expected,
        } => fmt2(
            lang,
            K(DETAIL, "DwordNotConfigured"),
            default_val,
            expected,
        ),
        ScanDetailKind::DwordUnknownHive { hive } => fmt1(
            lang,
            K(DETAIL, "DwordUnknownHive"),
            hive,
        ),
        ScanDetailKind::NoGpuAdapter { vendor } => fmt1(
            lang,
            K(DETAIL, "NoGpuAdapter"),
            vendor,
        ),
        ScanDetailKind::ServiceOptimized { mode } => fmt1(
            lang,
            K(DETAIL, "ServiceOptimized"),
            localize_service_start_mode(lang, *mode),
        ),
        ScanDetailKind::ServiceCurrent { current, target } => fmt2(
            lang,
            K(DETAIL, "ServiceCurrent"),
            localize_service_start_mode(lang, *current),
            localize_service_start_mode(lang, *target),
        ),
        ScanDetailKind::ServiceNotInstalled => pick(
            lang,
            K(DETAIL, "ServiceNotInstalled"),
        )
        .to_string(),
        ScanDetailKind::ServiceUnreadable => pick(
            lang,
            K(DETAIL, "ServiceUnreadable"),
        )
        .to_string(),
        ScanDetailKind::ServiceAbsent => pick(
            lang,
            K(DETAIL, "ServiceAbsent"),
        )
        .to_string(),
        ScanDetailKind::TaskFound { active } => fmt1(
            lang,
            K(DETAIL, "TaskFound"),
            localize_task_active_label(lang, *active, false),
        ),
        ScanDetailKind::TaskMatched { leaf, active } => fmt2(
            lang,
            K(DETAIL, "TaskMatched"),
            leaf,
            localize_task_active_label(lang, *active, false),
        ),
        ScanDetailKind::TaskDirect { leaf, active } => fmt2(
            lang,
            K(DETAIL, "TaskDirect"),
            leaf,
            localize_task_active_label(lang, *active, true),
        ),
        ScanDetailKind::TaskRequiresAdmin => pick(
            lang,
            K(DETAIL, "TaskRequiresAdmin"),
        )
        .to_string(),
        ScanDetailKind::TaskQueryError { err } => fmt1(
            lang,
            K(DETAIL, "TaskQueryError"),
            localize_error_text(lang, err),
        ),
        ScanDetailKind::TaskAbsentOptimized => pick(
            lang,
            K(DETAIL, "TaskAbsentOptimized"),
        )
        .to_string(),
        ScanDetailKind::TaskAbsentStock => pick(
            lang,
            K(DETAIL, "TaskAbsentStock"),
        )
        .to_string(),
        ScanDetailKind::AppxNoPackage => pick(
            lang,
            K(DETAIL, "AppxNoPackage"),
        )
        .to_string(),
        ScanDetailKind::AppxRemovedPs => pick(
            lang,
            K(DETAIL, "AppxRemovedPs"),
        )
        .to_string(),
        ScanDetailKind::AppxInstalledPs => pick(
            lang,
            K(DETAIL, "AppxInstalledPs"),
        )
        .to_string(),
        ScanDetailKind::AppxInstalled { package } => fmt1(
            lang,
            K(DETAIL, "AppxInstalled"),
            package,
        ),
        ScanDetailKind::AppxRemovedOptimized => pick(
            lang,
            K(DETAIL, "AppxRemovedOptimized"),
        )
        .to_string(),
    }
}

/// Localize a SQLite `LedgerEntry.action_type` token across all 8 languages.
pub fn localize_ledger_action(lang: Language, action_type: &str) -> String {
    let (is_revert, raw) = match action_type.strip_prefix("Revert:") {
        Some(rest) => (true, rest),
        None => (false, action_type),
    };
    let (kind, target) = match raw.split_once(':') {
        Some((k, t)) => (k, t),
        None => (raw, ""),
    };

    let localized_kind: &str = match kind {
        "RegistryDword" => I18n::translate(lang, TextKey::DiffActionRegDword),
        "RegistryString" => I18n::translate(lang, TextKey::DiffActionRegSz),
        "RegistryDelete" => I18n::translate(lang, TextKey::DiffActionRegDelete),
        "RegistryDeleteTree" => I18n::translate(lang, TextKey::DiffActionRegTreeDelete),
        "RegistryBinaryBit" => I18n::translate(lang, TextKey::DiffActionRegBinBit),
        "CompositeStringKey" => I18n::translate(lang, TextKey::DiffActionRegComposite),
        "RegistryDynamicDword" => I18n::translate(lang, TextKey::DiffActionRegDynamic),
        "PowerCfgSetting" | "PowerCfg" => I18n::translate(lang, TextKey::DiffActionPowerCfg),
        "ServiceState" => I18n::translate(lang, TextKey::DiffActionService),
        "ScheduledTask" => I18n::translate(lang, TextKey::DiffActionTask),
        "AppXPackage" | "AppXBatch" => I18n::translate(lang, TextKey::DiffActionAppx),
        "WindowsFeature" => I18n::translate(lang, TextKey::DiffActionWinFeature),
        "StartupApproved" | "Startup" => pick(
            lang,
            K(LEDGER_ACTION, "Startup"),
        ),
        "HostsBlock" => pick(
            lang,
            K(LEDGER_ACTION, "HostsBlock"),
        ),
        "GpuHags" => "GPU HAGS",
        "GpuMpo" => "GPU MPO",
        "GpuMsi" => "GPU MSI",
        "CoreParking" => pick(
            lang,
            K(LEDGER_ACTION, "CoreParking"),
        ),
        "CleanTargets" | "DiskCleanup" => pick(
            lang,
            K(LEDGER_ACTION, "DiskCleanup"),
        ),
        "App" => pick(
            lang,
            K(LEDGER_ACTION, "AppRemoval"),
        ),
        _ => I18n::translate(lang, TextKey::LedgerActionFallback),
    };

    let base = if target.is_empty() {
        if kind == "_" || localized_kind == I18n::translate(lang, TextKey::LedgerActionFallback) {
            format!("{}: {}", localized_kind, raw)
        } else {
            localized_kind.to_string()
        }
    } else {
        let localized_target = match (kind, target) {
            ("PowerCfg", "ActiveScheme") => pick(
                lang,
                K(LEDGER_ACTION, "ActiveScheme"),
            )
            .to_string(),
            ("PowerCfg", "UltimateScheme") => {
                tweak_i18n::localize_power_scheme_name(lang, "WinBlast0 Ultimate Performance")
                    .to_string()
            }
            ("PowerCfg", "Hibernation") => {
                I18n::translate(lang, TextKey::HibernationLabel).to_string()
            }
            ("PowerCfg", "UsbPowerSaving") => {
                I18n::translate(lang, TextKey::UsbPowerLabel).to_string()
            }
            ("CoreParking", "AllLogicalCores") => pick(
                lang,
                K(LEDGER_ACTION, "AllLogicalCores"),
            )
            .to_string(),
            ("HostsBlock", "TelemetryDomains") => pick(
                lang,
                K(LEDGER_ACTION, "TelemetryDomains"),
            )
            .to_string(),
            ("CleanTargets", "Execute") => {
                I18n::translate(lang, TextKey::SubTabDiskCleaner).to_string()
            }
            ("AppXBatch", "RemoveAllUsers") => pick(
                lang,
                K(LEDGER_ACTION, "RemoveAllUsers"),
            )
            .to_string(),
            _ => target.to_string(),
        };
        format!("{}: {}", localized_kind, localized_target)
    };

    if is_revert {
        format!("[{}] {}", I18n::translate(lang, TextKey::RevertLabel), base)
    } else {
        base
    }
}

/// Localize OneDrive Known Folder Move (KFM) diagnostic payloads across all 8 languages
/// while keeping filesystem paths, GUID markers, and account names intact.
pub fn localize_kfm_detail(lang: Language, raw_kfm: &str) -> String {
    if lang == Language::English {
        return raw_kfm.to_string();
    }
    let trimmed = raw_kfm.trim();
    if let Some((label, path)) = trimmed.split_once(" -> ") {
        let l_clean = label.trim();
        let (base_name, suffix) = if let Some(rest) = l_clean.strip_prefix("Desktop") {
            (I18n::translate(lang, TextKey::OneDriveKfmDesktop), rest)
        } else if let Some(rest) = l_clean.strip_prefix("Documents") {
            (I18n::translate(lang, TextKey::OneDriveKfmDocuments), rest)
        } else if let Some(rest) = l_clean.strip_prefix("Pictures") {
            (I18n::translate(lang, TextKey::OneDriveKfmPictures), rest)
        } else {
            (l_clean, "")
        };
        return format!("{}{} -> {}", base_name, suffix, path);
    }

    if let Some(rest) = trimmed.strip_prefix("OneDrive Account ") {
        return format!(
            "{} {}",
            I18n::translate(lang, TextKey::OneDriveKfmAccount),
            rest
        );
    }

    raw_kfm.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_i18n_all_languages_and_core_specs() {
        let sample_specs = [
            StatusMessageSpec::ScanningStart,
            StatusMessageSpec::ScanCompleted(168),
            StatusMessageSpec::ScanFailed("Hardware/Power error: Win32 error 13".into()),
            StatusMessageSpec::LanguageChanged(Language::Turkish),
            StatusMessageSpec::NothingStaged,
            StatusMessageSpec::BatchCompleted(12),
            StatusMessageSpec::CoreParkingUnparked,
            StatusMessageSpec::CoreParkingRestored,
            StatusMessageSpec::ExplorerRestartedOk,
            StatusMessageSpec::OneDriveRemoved,
            StatusMessageSpec::PresetActivated {
                kind: PresetKey::Gaming,
                count: 10,
            },
            StatusMessageSpec::HagsUpdated(true),
            StatusMessageSpec::MpoUpdated(false),
            StatusMessageSpec::DiskCleaned {
                mb: 120.5,
                files: 40,
                skipped: 2,
            },
        ];

        for lang in Language::ALL {
            for spec in &sample_specs {
                let s = localize_status(lang, spec);
                assert!(!s.is_empty(), "Empty status for {:?} on {:?}", lang, spec);
            }
        }
    }

    #[test]
    fn test_turkish_language_changed_status_message() {
        let msg = localize_status(
            Language::Turkish,
            &StatusMessageSpec::LanguageChanged(Language::Turkish),
        );
        assert_eq!(msg, "Dil Türkçe olarak değiştirildi.");
    }

    #[test]
    fn test_localize_error_text_prefixes() {
        let raw = "Hardware/Power error: Win32 error 0x0000000D (13)";
        let tr = localize_error_text(Language::Turkish, raw);
        assert!(tr.starts_with("Donanım/Güç hatası:"), "Actual: {}", tr);
        assert!(tr.contains("0x0000000D (13)"));

        let en = localize_error_text(Language::English, raw);
        assert_eq!(en, raw);
    }

    #[test]
    fn test_scan_detail_all_languages() {
        let kinds = [
            ScanDetailKind::NotApplicableBuild {
                current: 19041,
                min_build: 22000,
            },
            ScanDetailKind::RegValueRemoved,
            ScanDetailKind::RegValuePresent,
            ScanDetailKind::DwordOptimized { value: 1 },
            ScanDetailKind::DwordDefault { value: 0 },
            ScanDetailKind::ServiceOptimized { mode: 4 },
            ScanDetailKind::TaskFound { active: false },
            ScanDetailKind::AppxRemovedOptimized,
        ];

        for lang in Language::ALL {
            for kind in &kinds {
                let text = localize_scan_detail(lang, Some(kind), "Fallback Text");
                assert!(
                    !text.is_empty(),
                    "Empty detail for {:?} with {:?}",
                    lang,
                    kind
                );
            }
        }
    }
}
