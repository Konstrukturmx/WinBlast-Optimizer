//! Keys of the texts of the extended views ([`ViewTextKey`]). The texts of all 8 languages are in
//! `assets/i18n/<code>.toml`, section `[view]`, under the key's name.

use std::sync::OnceLock;

use strum::VariantArray;

use crate::core::lang_files;
use crate::core::i18n::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, strum::EnumString, strum::IntoStaticStr, strum::VariantArray)]
#[repr(usize)]
pub enum ViewTextKey {
    // ── Support / About View ───────────────────────────────────────────────
    AboutTitle,
    AboutSubtitle,
    AboutRepoLabel,
    AboutOpenGithub,
    AboutLicense,
    AboutReleaseNotesTitle,
    AboutBullet1,
    AboutBullet2,
    AboutBullet3,
    AboutBullet4,
    AboutBullet5,
    AboutBullet6,
    AboutBullet7,
    AboutBullet8,
    AboutStudioTitle,
    AboutStudioSubtitle,
    AboutActiveBadge,

    // ── Fault Diagnostics View ─────────────────────────────────────────────
    FaultTitle,
    FaultAlertBadgePrefix,
    FaultAlertBadgeSuffix,
    FaultSystemStable,
    FaultRescanBtn,
    FaultClearDumpsBtn,
    FaultPendingRebootWarn,
    FaultPendingRebootCbs,
    FaultPendingRebootWu,
    FaultPendingRebootRename,
    FaultYes,
    FaultNo,
    FaultPendingRebootClean,
    FaultMinidumpSectionTitle,
    FaultMinidumpEmpty,
    FaultSize,
    FaultCreated,

    // ── Performance Tests View ─────────────────────────────────────────────
    PerfTitle,
    PerfSubtitle,
    PerfStartBtn,
    PerfBenchmarkingStatus,
    PerfCompositeScoreTitle,
    PerfPoints,
    PerfHeroDesc,
    PerfCpuLabel,
    PerfRamLabel,
    PerfDiskLabel,
    PerfMultiCoreSuffix,
    PerfThroughputSuffix,
    PerfIoSuffix,

    // ── Windows Repair View ────────────────────────────────────────────────
    RepairTitle,
    RepairSubtitle,
    RepairRunBtn,
    RepairCommandLabel,
    RepairConsoleTitle,
    RepairReadyStatus,
    RepairDonePrefix,
    RepairErrPrefix,

    // ── Game Profiles View ─────────────────────────────────────────────────
    GameProfilesTitle,
    GameProfilesSubtitle,
    GameProfilesActiveBtn,
    GameProfilesApplyBtn,
    GameProfilesTarget,
    GameProfilesAppliedToast,
    GameProfilesRevertedToast,

    // ── Thermal Monitor View ───────────────────────────────────────────────
    ThermalTitle,
    ThermalSubtitle,
    ThermalRefreshBtn,
    ThermalActiveSensors,
    ThermalOemBanner,
    ThermalCpuPackage,
    ThermalGpuCore,
    ThermalMaxCore,
    ThermalThrottlingActive,
    ThermalThrottlingNone,
    ThermalFanRpm,
    ThermalComponentsTitle,

    // ── Disk Health View ───────────────────────────────────────────────────
    DiskTitle,
    DiskSubtitle,
    DiskRefreshBtn,
    DiskTrimAllBtn,
    DiskTrimSuccess,
    DiskGlobalTrimActive,
    DiskGlobalTrimDisabled,
    DiskDirectStorageSupported,
    DiskLifetimeWrites,
    DiskPowerOnHours,
    DiskHealthStatus,

    // ── Game Suitability View ──────────────────────────────────────────────
    SuitabilityTitle,
    SuitabilitySubtitle,
    SuitabilityHeroTitle,
    SuitabilityRating,
    SuitabilityReadyBadge,
    SuitabilityLimitedBadge,
    SuitabilityHardwareMatrixTitle,

    // ── Game Overlay View ──────────────────────────────────────────────────
    OverlayTitle,
    OverlaySubtitle,
    OverlayDisableGameBar,
    OverlayDisableGameBarDesc,
    OverlayDisableDvr,
    OverlayDisableDvrDesc,
    OverlayGameMode,
    OverlayGameModeDesc,
    OverlayActiveState,
    OverlayDisabledState,

    // ── Gaming Stats View ──────────────────────────────────────────────────
    GamingStatsTitle,
    GamingStatsSubtitle,
    GamingStatsRefreshBtn,
    GamingStatsActiveProcess,
    GamingStatsNoGame,
    GamingStatsFpsTelemetry,
    GamingStatsAvgFps,
    GamingStatsJitter,
    GamingStatsOptimizationNote,

    // ── Network Diagnostics View ───────────────────────────────────────────
    NetDiagTitle,
    NetDiagSubtitle,
    NetDiagPingBtn,
    NetDiagFlushDnsBtn,
    NetDiagFlushDnsSuccess,
    NetDiagAdapterLabel,
    NetDiagMtuLabel,
    NetDiagTcpAckLabel,
    NetDiagTcpNoDelayLabel,
    NetDiagDnsProbesTitle,

    HeaderInstant,
    HeaderNormal,
    FooterReportBug,
    DashboardCatBreakdownTitle,
    DashboardCatGaming,
    DashboardCatServices,
    DashboardCatPrivacy,
    DashboardCatHardware,
    DashboardUpdateReady,
    PowerPlanBalanced,
    PowerPlanHighPerf,
    PowerPlanPowerSaver,
    PowerPlanUltimate,
    PowerPlanWinBlastUltimate,
    FaultReportToGithub,
    FaultWhyPendingReboot,
    FaultCbsStagedDesc,
    FaultMorePendingFiles,
    FaultRestartPcNow,
    FaultClearPendingRenames,
    FaultOpenMinidumpFolder,
    FaultDismSectionTitle,
    FaultDismSectionDesc,
    FaultOpenRepairBtn,
    NetDiagDnsBenchmarkTitle,
    NetDiagDnsTrackedLabel,
    NetDiagSetDnsBtn,
    NetDiagResetDnsBtn,
    NetDiagLowLatencyBadge,
    NetDiagDefaultLatencyBadge,
    NetDiagFastStatus,
    NetDiagGoodStatus,
    NetDiagModerateStatus,
    NetDiagTimeoutStatus,
    NetDiagCatUltraLowLatency,
    NetDiagCatAnycast,
    NetDiagCatMalwareThreat,
    NetDiagCatAdTracker,
    NetDiagCatEnterprisePhishing,
    NetDiagCatHighPerfAnycast,
    NetDiagCatTier1Routing,
    NetDiagCatCyberThreat,
    NetDiagCatSecurityMalware,
    NetDiagCatZeroLogPrivacy,
    DriverBiosSubtitle,
    DriverBiosOnlineUpdateTitle,
    DriverBiosNoDevicesFound,
    DriverBiosMotherboardSection,
    DriverBiosFirmwareSection,
    DriverBiosGpuDriversSection,
    FpsBenchTitle,
    FpsBenchSubtitle,
    FpsBenchAvgFps,
    FpsBenchInputLatencyReduction,
    AutoCenterProfilesTitle,
    AutoCenterProfilesSubtitle,
    AutoCenterHealthAssessment,
    AutoCenterHealthPending,
    AutoCenterHealthRunPrompt,
    GamePrereqsTotalTracked,
    GamePrereqsVerified,
    GamePrereqsMissing,
    GameProfilesEmptyTitle,
    GameProfilesEmptyDesc,
    GamingStatsPriorityHigh,
    GamingStatsDx12Agility,
    GamingStatsWddmScheduling,
    GamingStatsFooterDesc,
    GoalPlannerTitle,
    GoalPlannerSubtitle,
    GoalPlannerPresetMaxFps,
    GoalPlannerPresetMaxPrivacy,
    GoalPlannerPresetBalanced,
    GoalPlannerSolvePrompt,
    GoalPlannerScheduleTitle,

    HudBackgroundHint,
    AboutDepthOn,
    AboutDepthOff,
    AboutNew7,
    AboutNew8,
    AboutNew9,
    DiskWritesNotAvailable,
    DiskWritesRequiresAdmin,
    NotScannedYet,
    NavSettings,
    NavBenchmarks,
    NavSensors,
    NavRepair,
    NavPresetsAutomation,
    NavGaming,
    NavWindowsSetup,
    SettingsTitle,
    SettingsSubtitle,
    SettingsLanguage,
    SettingsAppearance,
    SettingsThemeMode,
    SettingsColorScheme,
    SettingsZoom,
    SettingsZoomReset,
    SettingsApplyMode,
    SettingsInstantDesc,
    SettingsNormalDesc,
    ConfirmClickAgain,
    SettingsText,
    SettingsFont,
    SettingsTextPreview,
    SettingsTextRendering,
    SettingsTextSharp,
    SettingsTextCrisp,
    SettingsTextSmooth,
    SettingsTextClassic,
    SettingsTextSharpDesc,
    SettingsTextCrispDesc,
    SettingsTextSmoothDesc,
    SettingsTextClassicDesc,
    SettingsTextContrast,
    SettingsTextNote,
    COUNT,
}

impl ViewTextKey {
    pub const TOTAL_KEYS: usize = ViewTextKey::COUNT as usize;
}

/// Language-file section of [`ViewTextKey`] texts.
pub const SECTION: &str = "view";

/// Texts of `lang` in [`ViewTextKey`] order, read from its language file on first use (English for
/// a key the file lacks).
fn table(lang: Language) -> &'static [&'static str] {
    static TABLES: [OnceLock<Box<[&'static str]>>; 8] = [const { OnceLock::new() }; 8];
    TABLES[lang as usize].get_or_init(|| {
        ViewTextKey::VARIANTS[..ViewTextKey::TOTAL_KEYS]
            .iter()
            .map(|k| lang_files::text(lang, SECTION, k.into()).unwrap_or(""))
            .collect()
    })
}

/// Text of `key` in `lang`; `COUNT` (not a text) gives the first English text, as before.
#[inline]
pub fn tr_view(lang: Language, key: ViewTextKey) -> &'static str {
    match table(lang).get(key as usize) {
        Some(t) => t,
        None => table(Language::English).first().copied().unwrap_or(""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_view_translations_all_8_languages_complete() {
        for lang in Language::ALL {
            for key in &ViewTextKey::VARIANTS[..ViewTextKey::TOTAL_KEYS] {
                let name: &'static str = key.into();
                let text = lang_files::own(lang, SECTION, name).unwrap_or("");
                assert!(
                    !text.trim().is_empty(),
                    "Empty or missing view translation for language {:?} at key {}",
                    lang,
                    name
                );
                assert_eq!(tr_view(lang, *key), text);
            }
        }
        // Verify tr_view helper works safely across representative keys
        for lang in Language::ALL {
            assert!(!tr_view(lang, ViewTextKey::AboutTitle).trim().is_empty());
            assert!(!tr_view(lang, ViewTextKey::FaultTitle).trim().is_empty());
            assert!(!tr_view(lang, ViewTextKey::PerfTitle).trim().is_empty());
            assert!(!tr_view(lang, ViewTextKey::RepairTitle).trim().is_empty());
            assert!(!tr_view(lang, ViewTextKey::GamingStatsTitle)
                .trim()
                .is_empty());
            assert!(!tr_view(lang, ViewTextKey::NetDiagTitle).trim().is_empty());
        }
    }
}
