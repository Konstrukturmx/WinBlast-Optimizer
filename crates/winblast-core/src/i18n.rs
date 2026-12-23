//! Interface languages and the main UI text keys ([`TextKey`]) for WinBlast0.
//!
//! The texts of all 8 languages (English, Turkish, German, French, Spanish, Russian, Chinese,
//! Japanese) are in `assets/i18n/<code>.toml`, section `[ui]`, under the key's name.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use strum::VariantArray;

use crate::lang_files;

/// Supported interface languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[repr(u8)]
pub enum Language {
    #[default]
    English = 0,
    Turkish = 1,
    German = 2,
    French = 3,
    Spanish = 4,
    Russian = 5,
    Chinese = 6,
    Japanese = 7,
}

impl Language {
    /// Return the list of all available languages.
    pub const ALL: [Language; 8] = [
        Language::English,
        Language::Turkish,
        Language::German,
        Language::French,
        Language::Spanish,
        Language::Russian,
        Language::Chinese,
        Language::Japanese,
    ];

    /// Human-readable native label for UI selector.
    pub const fn label(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Turkish => "Türkçe",
            Language::German => "Deutsch",
            Language::French => "Français",
            Language::Spanish => "Español",
            Language::Russian => "Русский",
            Language::Chinese => "简体中文",
            Language::Japanese => "日本語",
        }
    }

    /// Two-letter ISO language code.
    pub const fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Turkish => "tr",
            Language::German => "de",
            Language::French => "fr",
            Language::Spanish => "es",
            Language::Russian => "ru",
            Language::Chinese => "zh",
            Language::Japanese => "ja",
        }
    }
}

/// Strongly-typed string catalog keys for complete UI coverage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, strum::EnumString, strum::IntoStaticStr, strum::VariantArray)]
#[repr(usize)]
pub enum TextKey {
    // 0..9: Navigation & Header
    AppTitle,
    AdminElevated,
    AdvancedMatrix,
    PrivacyShield,
    BackupCenter,
    LatencyTester,

    // 10..19: Navigation & Actions
    CoreParking,
    ApplySelected,
    ScanSystem,
    Scanning,
    PreviewDiff,
    ResetBaseline,
    SelectAll,
    DeselectAll,

    // 20..29: Presets & Parking
    LaptopBatteryPreset,
    UnparkAllCores,
    RestoreStockParking,
    RunLatencyTest,
    RunningTest,
    StatusOptimized,
    StatusNotApplied,
    StatusPartial,

    // 30..39: Status & Metrics
    StatusNotApplicable,
    SystemHealth,
    RamUsage,
    BackgroundProcesses,
    TimerResolution,
    ActiveOptimizations,
    CoreParkingTitle,
    CoreParkingSub,
    LiveCores,
    CoreStatusParked,

    // 40..49: Latency & Settings
    CoreStatusUnparked,
    LatencyTitle,
    LatencySub,
    DpcJitterPeak,
    AvgPingJitter,
    BeforeTest,
    GpuTuning,

    // 50..53: Vendor Alerts (from v0.4.0)
    NotSupportedOnSystem,
    ConditionFailed,
    WhatIsThis,
    Hide,

    // 54..63: New Navigation Groups & Theming (v0.5.0)
    SearchPlaceholder,
    CategoryAll,
    BeforeAfterImpact,

    // 64..73: Dashboard Metrics & Units (v0.5.0)
    BeforeAfterSub,
    FreedRam,
    ActiveRam,
    FewerProcesses,
    BaselineProfileActive,
    TweaksGained,
    CpuSparklineTitle,
    RamSparklineTitle,
    NoEligibleTweaks,
    ScanningEvaluating,

    // 74..83: Status, Risk & GPU Titles (v0.5.0)
    StatusReady,
    RiskSafe,
    RiskLow,
    RiskCaution,
    RiskHigh,
    RiskExtreme,
    GpuTuningTitle,
    GpuTuningSub,
    NoGpuDetected,
    NoPcieGpuDetected,

    // 84..93: Display Engine & MSI Controls (v0.5.0)
    DisplayEngineTitle,
    HagsTitle,
    EnableHags,
    DisableHags,
    HagsActiveStatus,
    HagsDisabledStatus,
    MpoTitle,

    // 94..103: MSI Priority & Vendor Headers (v0.5.0)
    DisableMpoFix,
    RestoreMpoDefault,
    MpoFixedStatus,
    MpoEnabledStatus,
    PcieMsiTitle,
    AdapterName,
    DevicePnpId,
    InterruptPriority,
    SwitchToLineIrq,

    // 104..113: MSI States, Vendor Grid & Changelog (v0.5.0)
    EnableMsiMode,
    PriorityLow,
    PriorityNormal,
    PriorityHigh,
    MsiEnabledStatus,
    MsiDisabledStatus,
    VendorSiliconTitle,
    GpuRequiredAlert,
    ProgressBarScanning,

    // 114..121: Progress Bar, Changelog & Dashboard Subtitles (v0.5.0)
    ProgressBarApplying,
    ProgressBarOptimized,
    ChangelogTitle,
    ChangelogClear,
    ChangelogEmpty,

    // 122..184: Exhaustive Multi-View, Modal & Control Localization (v0.6.0)
    NavStagedCount,
    AppliedBadge,
    RolledBackBadge,
    UndoBtn,
    CloseBtn,
    TweaksAvailable,
    SelectedTotal,
    BreaksLabel,
    PerfShort,
    PrivShort,
    ThreadsLabel,
    OptimizedLabel,
    WasLabel,
    DetectedGpuHeader,
    PcieAdapterPrefix,
    UnhideAll,
    InspectDiff,
    CompatibleLabel,
    HardwareTitle,
    HardwareSub,
    CpuCardTitle,
    GpuCardTitle,
    LatencyCardTitle,
    VendorLabel,
    ModelLabel,
    PhysicalCoresLabel,
    LogicalProcessorsLabel,
    TopologyLabel,
    HybridTopology,
    StandardTopology,
    RefreshLatencyBtn,
    PrivacyTitle,
    PrivacySub,
    PrivacyBlockedStat,
    PrivacyActiveStat,
    PrivacyPartialStat,
    HostsAuditTitle,
    BlockTelemetryHostsBtn,
    NeutralizeServicesBtn,
    RunAuditBtn,
    BackupTitle,
    BackupSub,
    CreateRestorePointBtn,
    RefreshRestorePointsBtn,
    ExportProfileBtn,
    ImportProfileBtn,
    RestorePointsTitle,
    NoRestorePoints,
    SqlLedgerTitle,
    ActiveChanges,
    CoreParkingStatusUnparked,
    CoreParkingStatusParked,
    RefreshCoresBtn,
    TotalLogicalCores,
    ActiveUnparked,
    ParkedSleeping,
    MinCoresAcDc,
    SaveBeforeBaselineBtn,
    NoLatencyRunYet,
    DiffModalTitle,
    DiffModalEmpty,

    // 185..240: v0.7.0 Clean & Apps, Startup & Tasks, Hardware Ext, Unattend & Status
    CleanAppsTitle,
    CleanAppsSub,
    StartupTasksTitle,
    StartupTasksSub,
    SubTabDiskCleaner,
    SubTabAppxFeatures,
    SubTabWinGet,
    SubTabStartupApps,
    SubTabScheduledTasks,
    SubTabServices,
    ScanCleanupTargets,
    CleanSelectedNow,
    TotalReclaimable,
    LastCleaned,
    ScanAppsFeatures,
    RemoveSelectedAppx,
    ProtectedCoreBadge,
    OptionalFeaturesTitle,
    RemoveOneDriveSafe,
    RemoveEdgeSafe,
    OneDriveKfmWarn,
    InstallSelectedWinGet,
    WinGetStatusReady,
    RefreshStartupInventory,
    HideMicrosoftTasks,
    FilterAll,
    ToggleEnable,
    ToggleDisable,
    StateRunning,
    StateStopped,
    StateEnabled,
    StateDisabled,
    MemoryDimmsTitle,
    StorageDrivesTitle,
    PlatformSecurityTitle,
    PowerMgrTitle,
    RestartExplorerBtn,
    HibernationLabel,
    UsbPowerLabel,
    SecureBootLabel,
    VbsHvciLabel,
    UnattendTitle,
    UnattendSub,
    UnattendBypassTpm,
    UnattendBypassMsa,
    UnattendSkipPrivacy,
    UnattendIncludeTweaks,
    UnattendExportBtn,
    LatencyRunningText,
    StatusScanningStart,
    LatencyClearBtn,
    AvgPingDns,
    LossLabel,
    MinLabel,
    AvgLabel,
    MaxLabel,
    JitterLabel,
    UnknownLabel,
    FirmwareLabel,
    BoardBiosLabel,
    UptimeLabel,
    HoursUnit,
    FreeLabel,
    UsedLabel,
    FastStartupLabel,
    StatusOn,
    StatusOff,
    UltimatePowerPlanBtn,
    FilesUnit,
    AdminBadge,
    SafetySafe,
    SafetyAi,
    SafetyCaution,
    DeselectAllBtn,
    BusyWorking,
    EmptyCleanTargets,
    EmptyAppxList,
    EmptyFeaturesList,
    EmptyWingetList,
    EmptyStartupList,
    EmptyTasksList,
    EmptyServicesList,
    EmptyMatrixList,
    ClearFiltersBtn,
    StartAuto,
    StartManual,
    StartDisabled,
    StartBootSys,
    PolicyLockedBadge,
    LedgerDbLabel,
    ExportedLabel,
    NonReversibleBadge,
    HostsLabel,
    UnattendPresetsLabel,
    UnattendPresetMinimal,
    UnattendPresetPrivacy,
    UnattendPresetGaming,
    UnattendAutoTimezone,
    UnattendArchToggle,
    DiffDefaultLabel,
    DiffTargetLabel,
    DiffStartLabel,
    DiffActionRemoveVal,
    DiffActionRemoveTree,
    DiffStateEnable,
    DiffStateDisable,
    DiffActionRemovePkg,
    DiffActionEnable,
    DiffActionDisable,
    CleanTempUser,
    CleanTempWin,
    CleanWinUpdate,
    CleanDeliveryOpt,
    CleanThumbnail,
    CleanCrashDumps,
    CleanPrefetch,
    CleanRecycleBin,
    SrcStartupAllUsers,
    SrcStartupCurrentUser,
    SrcLogonTask,
    SrcUwpStartup,
    RunTaskBtn,
    HagsUnsupportedNote,
    RevertLabel,
    AuditActiveWord,
    CleanErrorLabel,
    RefreshHardwareBtn,
    RunOnceBadge,
    LatencySnapshotTitle,

    // 320..384: v0.9.0 Complete Program-Wide Localization
    CoreLabel,
    PCoreLabel,
    ECoreLabel,
    StartupSrcHkcuRun,
    StartupSrcHklmRun,
    DiffActionRegDword,
    DiffActionRegSz,
    DiffActionRegDelete,
    DiffActionRegTreeDelete,
    DiffActionRegBinBit,
    DiffActionRegComposite,
    DiffActionRegDynamic,
    DiffActionPowerCfg,
    DiffActionService,
    DiffActionTask,
    DiffActionAppx,
    DiffActionWinFeature,
    DiffDefaultValName,
    LedgerActionFallback,
    OneDriveKfmDesktop,
    OneDriveKfmDocuments,
    OneDriveKfmPictures,
    OneDriveKfmAccount,

    // 385..419: Navigation Bar & Driver Online Scanning (v1.1.0)
    NavSystemPanel,
    NavHardware,
    NavDriverBios,
    NavPerfTests,
    NavFaultDiag,
    NavLatency,
    NavCoreParking,
    NavThermal,
    NavDisks,
    NavGamingStats,
    NavFpsBench,
    NavNetwork,
    NavFpsOptimization,
    NavGoalPlanner,
    NavGameProfiles,
    NavGameOverlay,
    NavGameSuitability,
    NavCleanApps,
    NavStartupTasks,
    NavWindowsRepair,
    NavBackupReport,
    NavGpuMsiHags,
    NavPrivacyShield,
    NavSupportAbout,
    DriverScanOnline,
    DriverUpToDate,
    DriverUpdateAvailable,
    DriverDownloadInstall,
    DriverInstalling,
    DriverInstalledSuccess,

    // 420..426: v1.3.0 Theming & UI Enhancements
    QuickActionsTitle,
    SelectAllCategory,
    RevertSelected,
    ExportSelected,

    // 427..443: v1.4.0 Features & Diagnostics
    NavGamePrereqs,
    DriverSearchPlaceholder,
    DriverFilterAll,
    DriverFilterDisplay,
    DriverFilterNetwork,
    DriverFilterAudio,
    DriverFilterStorage,
    GamePrereqsTitle,
    GamePrereqsSub,
    GamePrereqsInstallAll,
    GamePrereqsScan,
    AutomationTitle,
    AutomationSub,
    AutomationOneClick,

    // 444..465: Dashboard Localized Content & Quick Actions
    DashboardSubtitle,
    DashboardHwSummaryTitle,
    DashboardHwCpu,
    DashboardHwGpu,
    DashboardHwRam,
    DashboardHwPlatform,
    DashboardHwOptimizationRules,
    DashboardQaFpsTitle,
    DashboardQaFpsDesc,
    DashboardQaFpsBtn,
    DashboardQaCleanTitle,
    DashboardQaCleanDesc,
    DashboardQaCleanBtn,
    DashboardQaCpuTitle,
    DashboardQaCpuDesc,
    DashboardQaCpuBtn,
    DashboardQaDriverTitle,
    DashboardQaDriverDesc,
    DashboardQaDriverBtn,
    DashboardQaFaultTitle,
    DashboardQaFaultDesc,
    DashboardQaFaultBtn,

    // 466..509: v1.5.0 Admin Relaunch, Updater, Sorting & Unified Hubs
    AdminRequiredTitle,
    AdminRequiredDesc,
    RelaunchAdminBtn,
    UpdateCheckBtn,
    UpdateChecking,
    UpdateAvailableBadge,
    UpdateUpToDate,
    UpdateDownloadInstallBtn,
    UpdateDownloading,
    UpdateReadyRestartBtn,
    UpdateFailedMsg,
    SortOrderLabel,
    SortNameAsc,
    SortNameDesc,
    SortCategory,
    SortRisk,
    SortStatus,
    NavGamingHub,
    MatrixPresetsTitle,
    BatchActionsTitle,
    RevertDefaultsBtn,
    DeselectCategoryBtn,
    ValueDetecting,
    SelectSafeAiBtn,
    DisableSelectedBtn,
    EnableSelectedBtn,
    FilterActive,
    FilterInactive,
    SortActiveFirst,
    SortInactiveFirst,
    SortSource,
    GamingNotMeasured,
    GamingNoGameDetected,
    GameProfileHighPriority,
    GameProfileDisableFso,
    GameProfileUnparkCores,
    GamingDetectHint,
    PrereqStateInstalled,
    PrereqStateMissing,
    PrereqStateInstalling,
    PrereqStateFailed,
    PrereqVersionLabel,
    PrereqNotDetected,
    PrereqsEmpty,
    PrereqsNoMatch,
    NetPrimaryLabel,
    NetSecondaryLabel,
    NetTimeout,
    NetNotProbed,
    PrereqInstallBtn,
    PrereqReinstallBtn,
    AboutTagline,
    AboutBuiltWith,
    AboutWhatsNewTitle,
    AboutNew1,
    AboutNew2,
    AboutNew3,
    AboutNew4,
    AboutNew5,
    AboutNew6,
    SearchClearA11y,
    AutoTrimMemoryBtn,
    AutoTuneResultsTitle,
    AutoAppliedLabel,
    AutoFailedSkippedLabel,
    AutoTrimmedTitle,
    AutoProfileGaming,
    AutoProfileAudio,
    AutoProfileWorkstation,
    AutoPlanPreviewTitle,
    AutoScheduledTitle,
    DriverRescanBios,
    DriverCatChipset,
    DriverBackupBtn,
    ThermalThresholdLabel,
    DriverDownloading,
    DriverReadyToInstall,
    DriverProviderLabel,
    DriverCurrentLabel,
    DriverLatestLabel,
    DriverDateLabel,
    BiosReleaseDateLabel,
    BiosUefiBootLabel,
    BiosBootActive,
    BiosBootLegacy,
    // 1.7.0 visual layer: command palette, reduced motion, risk tooltips, toasts
    PaletteOpenTip,
    PalettePlaceholder,
    PaletteSearchTweaks,
    PaletteNoResults,
    PaletteHint,
    PaletteToggleTheme,
    PaletteToggleMotion,
    ReducedMotionLabel,
    ReducedMotionDesc,
    RiskTipSafe,
    RiskTipLow,
    RiskTipModerate,
    RiskTipHigh,
    RiskTipExtreme,
    ToastDismiss,
    // 1.7.0 visual layer: previously hard-coded English labels
    RepairRunAllBtn,
    AutomationAssessHealthBtn,
    TopbarElevatedShort,
    TopbarAdminShort,
    DriverScanningCatalogs,
    DriverScanHint,
    SecureBootActive,
    SecureBootDisabled,
    HudOptimizing,
    AutomationMoreSuffix,
}

impl TextKey {
    pub const COUNT: usize = 489;
}

/// Language-file section of [`TextKey`] texts.
pub const SECTION: &str = "ui";

/// Texts of `lang` in [`TextKey`] order, read from its language file on first use (English for a
/// key the file lacks).
fn table(lang: Language) -> &'static [&'static str] {
    static TABLES: [OnceLock<Box<[&'static str]>>; 8] = [const { OnceLock::new() }; 8];
    TABLES[lang as usize].get_or_init(|| {
        TextKey::VARIANTS
            .iter()
            .map(|k| lang_files::text(lang, SECTION, k.into()).unwrap_or(""))
            .collect()
    })
}

/// Localization helper service.
pub struct I18n;

impl I18n {
    /// Backward-compatible static get helper.
    #[inline(always)]
    pub fn get(lang: Language, key: TextKey) -> &'static str {
        Self::translate(lang, key)
    }

    /// O(1) lookup in the language's table (built on first use).
    #[inline]
    pub fn translate(lang: Language, key: TextKey) -> &'static str {
        table(lang).get(key as usize).copied().unwrap_or("")
    }

    /// Locale-safe lowercase & diacritic search folding handling Turkish `İ`/`ı` -> `i`
    /// alongside Turkish/European diacritic folding and ASCII lowercase.
    pub fn fold_search_str(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        for ch in s.chars() {
            match ch {
                'İ' | 'I' | 'ı' | 'i' | 'î' | 'ï' | 'í' | 'Î' | 'Ï' | 'Í' => out.push('i'),
                'ş' | 'Ş' => out.push('s'),
                'ğ' | 'Ğ' => out.push('g'),
                'ü' | 'Ü' | 'û' | 'ú' | 'ù' | 'Û' | 'Ú' | 'Ù' => out.push('u'),
                'ö' | 'Ö' | 'ó' | 'ô' | 'ò' | 'Ó' | 'Ô' | 'Ò' => out.push('o'),
                'ç' | 'Ç' => out.push('c'),
                'ä' | 'à' | 'â' | 'á' | 'Ä' | 'À' | 'Â' | 'Á' => out.push('a'),
                'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => out.push('e'),
                'ñ' | 'Ñ' => out.push('n'),
                _ => {
                    for lower in ch.to_lowercase() {
                        if !matches!(lower, '\u{0300}'..='\u{036f}') {
                            out.push(lower);
                        }
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_i18n_all_languages_populated() {
        for lang in Language::ALL {
            let title = I18n::translate(lang, TextKey::AppTitle);
            assert_eq!(title, "WinBlast Optimizer");
        }
    }

    #[test]
    fn test_turkish_translation() {
        assert_eq!(
            I18n::translate(Language::Turkish, TextKey::GpuTuning),
            "GPU Ayarları"
        );
        assert_eq!(
            I18n::translate(Language::Turkish, TextKey::ChangelogTitle),
            "Canlı Değişiklik Günlüğü & İşlem Geçmişi"
        );
        assert_eq!(
            I18n::translate(Language::Turkish, TextKey::NavStagedCount),
            "Bekleyen"
        );
        assert_eq!(
            I18n::translate(Language::Turkish, TextKey::LedgerDbLabel),
            "İşlem Defteri DB:"
        );
        assert_ne!(
            I18n::translate(Language::Turkish, TextKey::DeselectAll),
            I18n::translate(Language::Turkish, TextKey::DeselectAllBtn)
        );
    }

    #[test]
    fn test_all_languages_and_all_keys_exhaustive() {
        for lang in Language::ALL {
            assert_eq!(TextKey::VARIANTS.len(), TextKey::COUNT);
            for key in TextKey::VARIANTS {
                let name: &'static str = key.into();
                let text = lang_files::own(lang, SECTION, name).unwrap_or("");
                assert!(
                    !text.trim().is_empty(),
                    "Empty or missing translation for lang {:?} at key {}",
                    lang,
                    name
                );
                assert_eq!(I18n::translate(lang, *key), text);
            }
        }
    }

    #[test]
    fn test_left_menu_translations_all_8_languages() {
        let left_menu_keys = [
            TextKey::NavSystemPanel,
            TextKey::NavHardware,
            TextKey::NavDriverBios,
            TextKey::NavPerfTests,
            TextKey::NavFaultDiag,
            TextKey::NavLatency,
            TextKey::NavCoreParking,
            TextKey::NavThermal,
            TextKey::NavDisks,
            TextKey::NavGamingStats,
            TextKey::NavFpsBench,
            TextKey::NavNetwork,
            TextKey::NavFpsOptimization,
            TextKey::NavGoalPlanner,
            TextKey::NavGameProfiles,
            TextKey::NavGameOverlay,
            TextKey::NavGameSuitability,
            TextKey::NavCleanApps,
            TextKey::NavStartupTasks,
            TextKey::NavWindowsRepair,
            TextKey::NavBackupReport,
            TextKey::NavGpuMsiHags,
            TextKey::NavPrivacyShield,
            TextKey::NavSupportAbout,
        ];

        for lang in Language::ALL {
            for &key in &left_menu_keys {
                let trans = I18n::translate(lang, key);
                assert!(
                    !trans.trim().is_empty(),
                    "Left menu key {:?} empty for language {:?}",
                    key,
                    lang
                );
            }
        }
    }

    #[test]
    fn test_fold_search_str_turkish_and_ascii() {
        assert_eq!(
            I18n::fold_search_str("İSTANBUL IŞIK NVIDIA"),
            "istanbul isik nvidia"
        );
        assert_eq!(
            I18n::fold_search_str("Çeşitli Güç Öğesi Ücretsiz"),
            "cesitli guc ogesi ucretsiz"
        );
        assert_eq!(
            I18n::fold_search_str("Écran Démarrage Réseau Ñandú"),
            "ecran demarrage reseau nandu"
        );
        assert_eq!(
            I18n::fold_search_str("Ärger Öffnen Über"),
            "arger offnen uber"
        );
        assert_eq!(I18n::fold_search_str("Recall AI"), "recall ai");
    }
}
