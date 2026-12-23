//! System execution and sensing backend abstraction (`SystemBackend`, `RealBackend`, `SandboxEnv`).
//!
//! Decouples hardware, registry, SCM service, Task Scheduler, AppX, hosts, and telemetry calls
//! from live OS globals so WinBlast0 can execute both against live Windows systems and against
//! an isolated, parallel-safe in-memory + temp-dir sandbox environment for automated E2E testing.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};

use chrono::Utc;
use uuid::Uuid;

use crate::backup::restore_point::{self, RestorePoint};
use crate::core::elevation;
use crate::core::error::{Result, WinBlastError};
use crate::core::os_detect::WindowsInfo;
use crate::core::reg_helpers::{
    validate_registry_mutation_path, RegRawSnapshot, RegStringValue, RegTreeSnapshot,
};
use crate::core::risk::{
    normalize_reg_value_name, FeatureInstallState, OptionalFeatureKind, TweakAction,
    TweakDefinition,
};
use crate::hardware::cpu::CpuInfo;
use crate::hardware::gpu::{self, DetectedGpu, GpuVendor};
use crate::hardware::latency::LatencySnapshot;
use crate::hardware::monitor::{SystemMetrics, SystemMonitor};
use crate::hardware::net_latency::{
    self, DpcJitterResult, LatencyBenchmarkSnapshot, TargetPingResult,
};
use crate::hardware::parking::{self, CoreParkingState, CoreStatus};
use crate::hardware::power::{self, HibernationStatus, PowerSchemeInfo};
use crate::hardware::sys_inventory::{
    self, DriveMediaKind, PlatformSecurityInfo, RamDimmInfo, StorageVolumeInfo,
};
use crate::scanner::appx_scanner::AppxCache;
use crate::scanner::task_scanner::{normalize_task_path, TaskCache};
use crate::tools::cleaner::{
    CleanExecutionReport, CleanTargetKind, CleanTargetResult, CleanTargetScan,
};
use crate::tools::explorer_ctrl;
use crate::tools::features_apps::{
    self, AppxSafetyTier, InstalledAppxPackage, WindowsOptionalFeature,
};
use crate::tools::startup::{
    self, LiveScheduledTaskInfo, LiveServiceInfo, StartupEntry, StartupSource,
};

/// Stateful sampler trait for 1-second Task Manager telemetry updates.
pub trait MetricsSampler: Send {
    fn sample(&mut self) -> SystemMetrics;
    /// Total CPU load only, for the time the window is not visible; `None` until measured.
    fn sample_cpu(&mut self) -> Option<f32> {
        let m = self.sample();
        (!m.core_usages.is_empty()).then_some(m.cpu_usage)
    }
}

impl MetricsSampler for SystemMonitor {
    fn sample(&mut self) -> SystemMetrics {
        SystemMonitor::sample(self)
    }

    fn sample_cpu(&mut self) -> Option<f32> {
        SystemMonitor::sample_cpu(self)
    }
}

/// Abstract OS sensing and mutation backend.
pub trait SystemBackend: Send + Sync + 'static {
    fn is_elevated(&self) -> bool;
    fn detect_os(&self) -> Result<WindowsInfo>;
    fn default_ledger_path(&self) -> PathBuf;
    fn default_profile_path(&self) -> PathBuf;

    // Registry
    fn reg_get_dword(&self, hive: &str, path: &str, name: &str) -> Option<u32>;
    fn reg_set_dword(&self, hive: &str, path: &str, name: &str, value: u32) -> Result<()>;
    fn reg_delete_value(&self, hive: &str, path: &str, name: &str) -> Result<()>;

    // Vendor-aware & extended lossless Registry primitives
    fn reg_get_dword_for_vendor(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        gpu_vendor: Option<&str>,
    ) -> Option<u32> {
        let _ = gpu_vendor;
        self.reg_get_dword(hive, path, name)
    }
    fn reg_set_dword_for_vendor(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        value: u32,
        gpu_vendor: Option<&str>,
    ) -> Result<()> {
        let _ = gpu_vendor;
        self.reg_set_dword(hive, path, name, value)
    }
    fn reg_delete_value_for_vendor(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        gpu_vendor: Option<&str>,
    ) -> Result<()> {
        let _ = gpu_vendor;
        self.reg_delete_value(hive, path, name)
    }
    fn reg_get_string(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        gpu_vendor: Option<&str>,
    ) -> Option<RegStringValue>;
    fn reg_set_string(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        value: &str,
        expand_sz: bool,
        gpu_vendor: Option<&str>,
    ) -> Result<()>;
    fn reg_get_binary(&self, hive: &str, path: &str, name: &str) -> Option<Vec<u8>>;
    fn reg_set_binary(&self, hive: &str, path: &str, name: &str, bytes: &[u8]) -> Result<()>;
    fn reg_get_raw(&self, hive: &str, path: &str, name: &str) -> Option<RegRawSnapshot>;
    fn reg_set_raw(&self, hive: &str, path: &str, name: &str, raw: &RegRawSnapshot) -> Result<()>;
    fn reg_key_exists(&self, hive: &str, path: &str) -> bool;
    fn reg_snapshot_tree(&self, hive: &str, path: &str) -> Result<Option<RegTreeSnapshot>>;
    fn reg_delete_tree(&self, hive: &str, path: &str) -> Result<()>;
    fn reg_restore_tree(&self, hive: &str, path: &str, snapshot: &RegTreeSnapshot) -> Result<()>;
    /// True when reading `path` fails with access denied (scan shows "needs admin", D5 / F-12).
    fn reg_read_denied(&self, hive: &str, path: &str) -> bool {
        let _ = (hive, path);
        false
    }

    // Literal (per concrete key) registry primitives used by the write-ahead ledger (F-3, F-13,
    // F-16). Defaults delegate to the routing variants, which is exact for backends that do not
    // expand placeholders (the sandbox).
    /// Concrete key paths a catalog path resolves to (network-interface GUIDs, GPU class subkeys).
    fn reg_resolve_paths(
        &self,
        hive: &str,
        path: &str,
        gpu_vendor: Option<&str>,
        delete_mode: bool,
    ) -> Result<Vec<String>> {
        let _ = (hive, gpu_vendor, delete_mode);
        Ok(vec![path.to_string()])
    }
    fn reg_set_dword_literal(&self, hive: &str, path: &str, name: &str, value: u32) -> Result<()> {
        self.reg_set_dword(hive, path, name, value)
    }
    fn reg_set_string_literal(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        value: &str,
        expand_sz: bool,
    ) -> Result<()> {
        self.reg_set_string(hive, path, name, value, expand_sz, None)
    }
    fn reg_delete_value_literal(&self, hive: &str, path: &str, name: &str) -> Result<()> {
        self.reg_delete_value(hive, path, name)
    }
    /// Delete `path` if it is empty (no values, no subkeys); otherwise leave it.
    fn reg_delete_key_if_empty(&self, hive: &str, path: &str) -> Result<()> {
        let _ = (hive, path);
        Ok(())
    }

    // Hardware telemetry & dynamic formula support
    fn total_physical_ram_kb(&self) -> u64;
    fn logical_core_count(&self) -> u32;
    fn detect_platform_security(&self) -> PlatformSecurityInfo;

    // Power Management (native powrprof.dll)
    fn get_active_power_scheme(&self) -> Result<String>;
    fn list_power_schemes(&self) -> Vec<PowerSchemeInfo>;
    fn set_active_power_scheme(&self, scheme_guid: &str) -> Result<()>;
    fn create_and_activate_performance_plan(&self) -> Result<String>;
    fn read_power_setting_index(
        &self,
        scheme_guid: Option<&str>,
        subgroup_guid: &str,
        setting_guid: &str,
    ) -> Result<(u32, u32)>;
    fn write_power_setting_index(
        &self,
        scheme_guid: Option<&str>,
        subgroup_guid: &str,
        setting_guid: &str,
        ac: Option<u32>,
        dc: Option<u32>,
        unhide: bool,
    ) -> Result<()>;
    /// Effective values per side; a side that cannot be read is `None` (never invented).
    fn read_power_setting_exact(
        &self,
        scheme_guid: Option<&str>,
        subgroup_guid: &str,
        setting_guid: &str,
    ) -> Result<(Option<u32>, Option<u32>)> {
        let _ = (scheme_guid, subgroup_guid, setting_guid);
        Err(WinBlastError::Hardware("Power values are not readable here".into()))
    }
    /// Allowed values, range, step and unit of a power setting.
    fn power_setting_info(&self, subgroup_guid: &str, setting_guid: &str) -> power::PowerSettingInfo {
        let _ = (subgroup_guid, setting_guid);
        power::PowerSettingInfo::default()
    }
    /// Factory default of a power setting in a plan; `None` when Windows has none.
    fn power_setting_default(
        &self,
        scheme_guid: &str,
        subgroup_guid: &str,
        setting_guid: &str,
    ) -> Option<(u32, u32)> {
        let _ = (scheme_guid, subgroup_guid, setting_guid);
        None
    }
    /// Battery and lid presence; `None` = unknown.
    fn power_capabilities(&self) -> Option<power::PowerCapabilities> {
        None
    }
    /// Whether `HKCU` belongs to the signed-in user; `None` = unknown.
    fn hkcu_is_session_user(&self) -> Option<bool> {
        None
    }
    /// DNS of an adapter (`None` = the one with the default route).
    fn read_dns_state(&self, _guid: Option<&str>) -> Result<crate::tools::dns_config::DnsState> {
        Err(WinBlastError::TweakFailed("DNS settings are not available".into()))
    }
    fn write_dns_servers(&self, _guid: &str, _v4: &[String], _v6: &[String]) -> Result<()> {
        Err(WinBlastError::TweakFailed("DNS settings are not available".into()))
    }
    fn write_doh_server(
        &self,
        _ip: &str,
        _doh: Option<&crate::tools::dns_config::DohServer>,
    ) -> Result<()> {
        Err(WinBlastError::TweakFailed("DNS settings are not available".into()))
    }
    /// Names can be resolved.
    fn test_dns_lookup(&self) -> bool {
        false
    }
    /// System Protection of drive C; `None` = unknown.
    fn system_protection(&self) -> Option<bool> {
        None
    }
    fn set_system_protection(&self, _on: bool) -> Result<()> {
        Err(WinBlastError::TweakFailed("System Protection is not available".into()))
    }
    /// The desktop is used over Remote Desktop.
    fn is_remote_session(&self) -> bool {
        false
    }
    /// Enabled services that need each of these services (lower-case name -> dependents).
    fn service_dependents(&self, _services: &[&str]) -> HashMap<String, Vec<String>> {
        HashMap::new()
    }
    fn query_hibernation_status(&self) -> HibernationStatus;
    fn set_hibernation_enabled(&self, enable: bool) -> Result<HibernationStatus>;
    fn set_usb_root_hub_power_saving(&self, disable_power_saving: bool) -> Result<usize>;
    fn set_usb_power_saving_enabled(&self, enable: bool) -> Result<usize> {
        self.set_usb_root_hub_power_saving(!enable)
    }

    // Services
    fn get_service_start_type(&self, service_name: &str) -> Option<u32>;
    /// Start type with "not installed" and "could not be read" kept apart.
    fn probe_service_start(&self, service_name: &str) -> crate::scanner::service_scanner::ServiceStart {
        use crate::scanner::service_scanner::ServiceStart;
        match self.get_service_start_type(service_name) {
            Some(v) => ServiceStart::Start(v),
            None => ServiceStart::NotInstalled,
        }
    }
    fn set_service_start_type(&self, service_name: &str, start_type: u32) -> Result<()>;

    // Scheduled Tasks
    fn load_task_cache(&self) -> TaskCache;
    fn get_task_enabled(&self, task_path: &str) -> Option<bool>;
    fn set_scheduled_task_enabled(&self, task_path: &str, enable: bool) -> Result<()>;

    // AppX Packages
    fn load_appx_cache(&self) -> AppxCache;
    fn remove_appx_package(&self, package_family: &str) -> Result<()>;

    // Hosts File
    fn read_hosts_file(&self) -> Option<String>;
    /// Whether the hosts file exists, also when its text cannot be read.
    fn hosts_file_exists(&self) -> bool {
        self.read_hosts_file().is_some()
    }
    /// `HKLM` paths of the USB root hubs' device parameters.
    fn usb_hub_power_keys(&self) -> Vec<String> {
        Vec::new()
    }
    fn write_hosts_file(&self, content: &str) -> Result<()>;
    fn block_telemetry_hosts(&self, hosts: &[&str]) -> Result<usize>;

    // VSS System Restore Points
    fn list_restore_points(&self) -> Result<Vec<RestorePoint>>;
    fn create_restore_point(&self, description: &str) -> Result<()>;
    fn ensure_preflight_restore_point(&self, description: &str) -> Result<bool> {
        let points = self.list_restore_points()?;
        if !points.is_empty() {
            let now_utc = chrono::Utc::now();
            let max_age_chrono = chrono::Duration::hours(24);
            for point in &points {
                if let Some(created_at) =
                    restore_point::parse_restore_point_time(&point.creation_time)
                {
                    let diff = now_utc.signed_duration_since(created_at);
                    if diff >= -chrono::Duration::minutes(5) && diff <= max_age_chrono {
                        return Ok(false);
                    }
                }
            }
        }
        self.create_restore_point(description)?;
        Ok(true)
    }

    // Hardware & Telemetry
    fn detect_cpu(&self) -> CpuInfo;
    fn detect_gpus(&self) -> Vec<DetectedGpu>;
    fn set_gpu_msi_mode(
        &self,
        pnp_instance_id: &str,
        enable: bool,
        priority: u32,
    ) -> std::io::Result<()>;
    fn is_hags_enabled(&self) -> bool;
    fn set_hags(&self, enable: bool) -> std::io::Result<()>;
    fn is_mpo_disabled(&self) -> bool;
    fn set_mpo_disabled(&self, disable: bool) -> std::io::Result<()>;
    fn detect_core_parking(&self) -> CoreParkingState;
    fn detect_core_parking_sampled(&self) -> CoreParkingState {
        self.detect_core_parking()
    }
    fn unpark_all_cores(&self) -> Result<()>;
    fn restore_stock_parking(&self) -> Result<()>;
    /// Windows power-mode overlay GUID (Settings → Power mode).
    fn get_power_overlay(&self) -> Result<String> {
        Err(WinBlastError::Hardware("Power mode is not available".into()))
    }
    fn set_power_overlay(&self, _guid: &str) -> Result<()> {
        Err(WinBlastError::Hardware("Power mode is not available".into()))
    }
    /// NVIDIA board power limits (watts).
    fn gpu_power_limits(&self) -> Result<crate::modes::thermal_modes::GpuPowerLimits> {
        Err(WinBlastError::Hardware("No adjustable GPU power limit".into()))
    }
    fn set_gpu_power_limit(&self, _watts: u32) -> Result<()> {
        Err(WinBlastError::Hardware("No adjustable GPU power limit".into()))
    }
    /// Supported firmware fan interface (ASUS ATK / Lenovo Legion), if present.
    fn vendor_fan_control(&self) -> Option<crate::modes::thermal_modes::VendorFan> {
        None
    }
    fn set_vendor_fan_mode(
        &self,
        _kind: crate::modes::thermal_modes::VendorKind,
        _mode: u32,
    ) -> Result<()> {
        Err(WinBlastError::Hardware("No supported vendor fan interface".into()))
    }
    /// Fan control of the graphics card: `None` = not offered, `Some(None)` = the card's own curve.
    fn gpu_fan_control(&self) -> Option<Option<u32>> {
        None
    }
    fn set_gpu_fan(&self, _pct: Option<u32>) -> Result<()> {
        Err(WinBlastError::Hardware("No adjustable graphics card fan".into()))
    }
    /// CPU temperature (raw) and graphics card load (%) for the automatic thermal mode.
    fn auto_mode_probe(&self) -> (Option<f32>, Option<f32>) {
        (None, None)
    }
    /// Live CPU and GPU clocks for Automatic and the Sensors page; nothing reported = `None`.
    fn read_clocks(&self) -> crate::hardware::clocks::Clocks {
        crate::hardware::clocks::Clocks::default()
    }
    /// Exact pre-change parking thresholds of the active plan (with its GUID); fails closed.
    fn capture_parking_snapshot(&self) -> Result<parking::ParkingSnapshot> {
        let scheme = self.get_active_power_scheme()?;
        let read_scheme = scheme.clone();
        parking::capture_parking_snapshot_exact_with(Some(scheme), |guid| {
            self.read_power_setting_exact(Some(&read_scheme), parking::SUB_PROCESSOR, guid)
        })
    }
    fn apply_parking_snapshot(&self, snap: &parking::ParkingSnapshot) -> Result<()> {
        let scheme = snap.scheme.as_deref();
        self.write_power_setting_index(
            scheme,
            parking::SUB_PROCESSOR,
            parking::CPMINCORES,
            Some(snap.min_ac),
            Some(snap.min_dc),
            false,
        )?;
        self.write_power_setting_index(
            scheme,
            parking::SUB_PROCESSOR,
            parking::CPMAXCORES,
            Some(snap.max_ac),
            Some(snap.max_dc),
            false,
        )?;
        for (guid, val_opt) in [
            (parking::CPMINCORES1, snap.min1),
            (parking::CPMAXCORES1, snap.max1),
        ] {
            if let Some((ac, dc)) = val_opt {
                if let Err(err) = self.write_power_setting_index(
                    scheme,
                    parking::SUB_PROCESSOR,
                    guid,
                    Some(ac),
                    Some(dc),
                    false,
                ) {
                    if !is_unsupported_power_guid_error(&err) {
                        tracing::warn!(
                            "Unexpected error restoring Class 1 core parking setting {}: {}",
                            guid,
                            err
                        );
                    }
                }
            }
        }
        Ok(())
    }
    fn capture_latency(&self) -> LatencySnapshot;
    /// Windows' recorded start-up times (Diagnostics-Performance event 100), oldest first. Empty
    /// when the log cannot be read (it needs administrator rights).
    fn boot_records(&self) -> Vec<crate::tools::prove::BootRecord>;
    fn run_latency_benchmark(&self, stage: &str) -> LatencyBenchmarkSnapshot;
    fn create_metrics_sampler(&self, max_history: usize) -> Box<dyn MetricsSampler>;

    // Disk Cleanup, Dynamic AppX, Optional Features, Edge/OneDrive & WinGet
    fn scan_clean_targets(&self) -> Vec<CleanTargetScan>;
    fn execute_clean_targets(&self, kinds: &[CleanTargetKind]) -> Result<CleanExecutionReport>;
    fn list_installed_appx_detailed(&self) -> Vec<InstalledAppxPackage>;
    fn remove_appx_batch(&self, families: &[String], remove_provisioned: bool) -> Result<usize>;
    fn list_optional_features(&self) -> Result<Vec<WindowsOptionalFeature>>;
    fn set_optional_feature(
        &self,
        name: &str,
        kind: OptionalFeatureKind,
        enable: bool,
    ) -> Result<FeatureInstallState>;
    fn check_onedrive_kfm_active(&self) -> Option<String>;
    fn uninstall_onedrive_safe(&self) -> Result<String>;

    /// Issue a ReTrim to every fixed volume (Optimize-Volume -ReTrim). Mutating; default impl
    /// refuses so wrapper/test backends can never reach the real disks by accident.
    fn run_trim_all(&self) -> Result<String> {
        Err(WinBlastError::Hardware("TRIM is not supported by this backend".into()))
    }

    /// Physical disk SMART / TRIM report (read-only probe).
    fn probe_disk_report(&self) -> crate::hardware::disks::DiskSubsystemReport {
        crate::hardware::disks::DiskSubsystemReport::probe()
    }

    /// CPU/GPU/board thermal snapshot (read-only probe).
    fn read_thermal_snapshot(&self) -> crate::hardware::thermal::SystemThermalSnapshot {
        crate::hardware::thermal::SystemThermalSnapshot::read()
    }

    /// Enumerate PnP devices and look up newer driver packages (read-only).
    fn scan_driver_updates(&self) -> Vec<crate::hardware::driver_update::DriverUpdateItem> {
        crate::hardware::driver_update::scan_online_drivers()
    }

    /// SMBIOS / UEFI / display-driver inventory (read-only).
    fn probe_bios_info(&self) -> crate::hardware::bios::BiosSystemInfo {
        crate::hardware::bios::BiosSystemInfo::probe()
    }

    /// Download, verify and install a driver package (mutating).
    fn install_driver(
        &self,
        item: &mut crate::hardware::driver_update::DriverUpdateItem,
        staging_dir: &std::path::Path,
    ) -> std::result::Result<String, String> {
        crate::hardware::driver_update::download_and_install_driver(item, staging_dir).map_err(|e| e.to_string())
    }

    /// Game profiles with their live IFEO "applied" state.
    fn list_game_profiles(&self) -> Vec<crate::tools::game_profiles::GameProfile> {
        crate::tools::game_profiles::GameProfile::all()
    }

    /// Apply or revert a game profile; returns the re-read applied state (mutating).
    fn set_game_profile(&self, profile: &crate::tools::game_profiles::GameProfile, apply: bool) -> std::result::Result<bool, String> {
        if apply {
            profile.apply()?;
        } else {
            profile.revert()?;
        }
        Ok(profile.check_applied())
    }

    /// Live Game Bar / DVR / Game Mode / FSE settings (read-only).
    fn read_game_overlay(&self) -> crate::tools::game_overlay::GameOverlaySettings {
        crate::tools::game_overlay::GameOverlaySettings::read_live()
    }

    /// Change one overlay setting and return the re-read settings (mutating).
    fn set_game_overlay(
        &self,
        setting: crate::tools::game_overlay::OverlaySetting,
        value: bool,
    ) -> std::result::Result<crate::tools::game_overlay::GameOverlaySettings, String> {
        use crate::tools::game_overlay::{GameOverlaySettings, OverlaySetting};
        let mut s = GameOverlaySettings::read_live();
        match setting {
            OverlaySetting::GameBarDisabled => s.set_game_bar_disabled(value)?,
            OverlaySetting::DvrDisabled => s.set_game_dvr_disabled(value)?,
            OverlaySetting::GameModeEnabled => s.set_game_mode_enabled(value)?,
        }
        Ok(GameOverlaySettings::read_live())
    }

    /// Detect installed gaming runtimes (DirectX, VC++, .NET, Vulkan…; read-only).
    fn scan_game_prereqs(&self) -> Vec<crate::tools::game_prereqs::GamePrerequisiteItem> {
        crate::tools::game_prereqs::scan_game_prereqs()
    }

    /// Download and install one runtime (mutating, network).
    fn install_game_prereq(&self, item: &mut crate::tools::game_prereqs::GamePrerequisiteItem) -> std::result::Result<String, String> {
        crate::tools::game_prereqs::install_prereq_cascade(item)
    }

    /// Running-game detection (read-only; frame metrics are not captured).
    fn probe_game_telemetry(&self) -> crate::tools::gaming_stats::LiveGameTelemetry {
        crate::tools::gaming_stats::LiveGameTelemetry::probe()
    }

    /// DNS latency probes + active interface / TCP settings (read-only, network I/O).
    fn probe_network(&self) -> crate::tools::network_diag::NetworkDiagnostics {
        crate::tools::network_diag::NetworkDiagnostics::probe_live()
    }

    /// DNS configuration actions (mutating).
    fn network_action(&self, action: &crate::tools::network_diag::NetAction) -> std::result::Result<String, String> {
        use crate::tools::network_diag::{NetAction, NetworkDiagnostics};
        match action {
            NetAction::FlushDns => NetworkDiagnostics::flush_dns(),
        }
    }

    /// Run one Windows repair routine (SFC, DISM, Winsock, WU reset…). Mutating and slow.
    fn run_repair_task(&self, id: &str) -> std::result::Result<String, String> {
        crate::tools::windows_repair::RepairTask::execute(id)
    }

    /// Quick CPU / RAM / disk benchmark (read-only, CPU-heavy).
    fn run_perf_benchmark(&self) -> crate::tools::performance_tests::BenchmarkScore {
        crate::tools::performance_tests::BenchmarkRunner::run_quick()
    }

    /// BSOD minidumps, pending-reboot locks and component-store state (read-only).
    fn scan_fault_report(&self) -> crate::tools::diagnostics::FaultDiagnosticsReport {
        crate::tools::diagnostics::FaultDiagnosticsReport::scan()
    }

    /// Run a Fault Diagnostics remediation (mutating; RestartSystem reboots the machine).
    fn fault_remediation(
        &self,
        action: crate::tools::diagnostics::FaultAction,
        report: &crate::tools::diagnostics::FaultDiagnosticsReport,
    ) -> std::result::Result<String, String> {
        use crate::tools::diagnostics::{FaultAction, FaultDiagnosticsReport};
        match action {
            FaultAction::ClearMinidumps => report.clear_minidumps().map(|n| format!("Removed {n} minidump file(s)")),
            FaultAction::ClearPendingRenames => FaultDiagnosticsReport::clear_pending_renames().map(|_| "Pending file renames cleared".into()),
            FaultAction::ClearCbsRebootFlags => FaultDiagnosticsReport::clear_cbs_reboot_flags().map(|_| "CBS reboot lock cleared".into()),
            FaultAction::RestartSystem => FaultDiagnosticsReport::restart_system().map(|_| "Restarting…".into()),
        }
    }

    /// Full system health assessment (read-only).
    fn assess_system_health(&self) -> crate::tools::automation::SystemHealthAssessment {
        crate::tools::automation::assess_system_health()
    }

    /// RAM cleaner: total, available and the memory lists now (read-only; the lists need admin).
    fn ram_snapshot(&self) -> crate::core::ram::MemorySnapshot {
        crate::tools::ram_cleaner::snapshot()
    }

    /// RAM cleaner: running programs with their memory (read-only, no admin needed).
    fn ram_processes(&self) -> std::result::Result<Vec<crate::core::ram::ProcessMemory>, String> {
        crate::tools::ram_cleaner::processes()
    }

    /// Process id of the window in front (read-only).
    fn ram_foreground_pid(&self) -> Option<u32> {
        crate::tools::ram_cleaner::foreground_pid()
    }

    /// Empty one system-wide memory area (mutating; cannot be undone, Windows refills it).
    fn ram_run_area(&self, area: crate::core::ram::MemoryArea) -> crate::core::ram::AreaRun {
        crate::tools::ram_cleaner::run_area(area)
    }

    /// Empty one program's working set; `exe_path` is checked again first (mutating).
    fn ram_trim_process(&self, pid: u32, exe_path: Option<&str>) -> std::result::Result<(), String> {
        crate::tools::ram_cleaner::trim_process(pid, exe_path)
    }

    /// Facts for the read-only memory checks (WMI, process list).
    fn ram_facts(&self) -> crate::core::ram::RamFacts {
        crate::tools::ram_cleaner::facts()
    }

    /// Task Scheduler XML of a WinBlast maintenance task (`Ok(None)` when not installed).
    fn maintenance_task_xml(
        &self,
        kind: crate::tools::automation::MaintenanceTaskKind,
    ) -> std::result::Result<Option<String>, String> {
        crate::tools::ram_cleaner::task_xml(kind.task_name())
    }

    /// Register a removed task again from its recorded XML (undo).
    fn restore_task_xml(&self, name: &str, xml: &str) -> std::result::Result<(), String> {
        crate::tools::ram_cleaner::restore_task_xml(name, xml)
    }

    /// Status of WinBlast scheduled maintenance tasks.
    fn list_maintenance_tasks(&self) -> Vec<crate::tools::automation::MaintenanceTaskStatus> {
        crate::tools::automation::query_all_maintenance_tasks()
    }

    /// Install (true) or remove (false) a WinBlast scheduled maintenance task (mutating).
    fn set_maintenance_task(
        &self,
        kind: crate::tools::automation::MaintenanceTaskKind,
        install: bool,
    ) -> std::result::Result<(), String> {
        if install {
            crate::tools::automation::install_maintenance_task(kind)
        } else {
            crate::tools::automation::remove_maintenance_task(kind)
        }
    }

    /// Export the installed driver package to a backup folder.
    fn backup_driver_package(
        &self,
        item: &crate::hardware::driver_update::DriverUpdateItem,
    ) -> std::result::Result<std::path::PathBuf, String> {
        crate::hardware::driver_update::backup_driver(item, None).map_err(|e| e.to_string())
    }
    fn remove_edge_preserve_webview2(&self) -> Result<String>;
    fn winget_install_package(&self, package_id: &str) -> Result<String>;

    // Startup Manager, Live Services, Live Scheduled Tasks, Safe Explorer & Reboot
    fn list_startup_entries(&self) -> Result<Vec<StartupEntry>>;
    fn set_startup_entry_enabled(&self, entry: &StartupEntry, enable: bool) -> Result<()>;
    fn set_startup_entry_enabled_by_id(&self, id: &str, enable: bool) -> Result<()>;
    fn list_live_services(&self) -> Result<Vec<LiveServiceInfo>>;
    fn list_live_tasks(&self) -> Vec<LiveScheduledTaskInfo>;
    fn run_scheduled_task(&self, task_path: &str) -> Result<()>;
    fn restart_explorer_safely(&self) -> Result<String>;
    fn broadcast_shell_settings_changed(&self);
    /// Make the running system use a value that is already stored.
    fn run_live_step(&self, _step: &crate::executor::live_effect::LiveStep) -> Result<()> {
        Ok(())
    }
    /// A disabled service that still runs after it was told to stop.
    fn service_keeps_running(&self, _service_name: &str) -> bool {
        false
    }
    /// Explorer is copying, moving or deleting files; restarting it would break that off.
    fn explorer_is_copying(&self) -> bool {
        false
    }
    fn request_system_reboot(&self) -> Result<()>;

    // Install and uninstall of WinBlast itself (`crate::tools::installer`). Outside the tweak
    // ledger: Install adds these files and the uninstall entry, Uninstall removes exactly them.
    /// Where the installed copy, its shortcut and the data live. `None` when a folder is unknown.
    fn install_layout(&self) -> Option<crate::tools::installer::InstallLayout> {
        None
    }
    /// Copy the running program file to `to`; refused unless it passes the signature check.
    fn install_program_file(&self, _from: &std::path::Path, _to: &std::path::Path) -> Result<()> {
        Err(WinBlastError::Install("not available in this backend".into()))
    }
    /// Size of a file in bytes, read from the file system.
    fn file_size(&self, path: &std::path::Path) -> Option<u64> {
        std::fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len())
    }
    /// Write a shortcut `link` that starts `target`.
    fn create_shortcut(&self, _link: &std::path::Path, _target: &std::path::Path, _description: &str) -> Result<()> {
        Err(WinBlastError::Install("not available in this backend".into()))
    }
    /// Remove a file or a folder tree (links are not followed); what cannot go now goes at the
    /// next restart.
    fn remove_path(&self, _path: &std::path::Path) -> Result<crate::core::install::Removal> {
        Err(WinBlastError::Install("not available in this backend".into()))
    }
    /// Delete the start-up tasks of every account; returns how many there were.
    fn remove_startup_tasks(&self) -> Result<usize> {
        Err(WinBlastError::Install("not available in this backend".into()))
    }
}

/// Live Windows OS backend delegating to Win32, Registry, SCM, schtasks, PowerShell, and sysinfo.
#[derive(Debug, Default)]
pub struct RealBackend;

pub use crate::core::data_dir::take_unused_history;

impl SystemBackend for RealBackend {
    fn is_elevated(&self) -> bool {
        elevation::is_elevated()
    }

    fn detect_os(&self) -> Result<WindowsInfo> {
        WindowsInfo::detect()
    }

    fn default_ledger_path(&self) -> PathBuf {
        crate::core::data_dir::data_dir().join(crate::core::data_dir::LEDGER_FILE)
    }

    fn default_profile_path(&self) -> PathBuf {
        crate::core::data_dir::data_dir().join("winblast0_profile.wb0")
    }

    fn reg_get_dword(&self, hive: &str, path: &str, name: &str) -> Option<u32> {
        crate::scanner::registry_scanner::get_dword(hive, path, name)
    }

    fn reg_set_dword(&self, hive: &str, path: &str, name: &str, value: u32) -> Result<()> {
        crate::executor::reg_mutator::set_dword(hive, path, name, value)
    }

    fn reg_delete_value(&self, hive: &str, path: &str, name: &str) -> Result<()> {
        crate::executor::reg_mutator::delete_value(hive, path, name)
    }

    fn reg_get_dword_for_vendor(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        gpu_vendor: Option<&str>,
    ) -> Option<u32> {
        crate::scanner::registry_scanner::get_dword_for_vendor(hive, path, name, gpu_vendor)
    }

    fn reg_set_dword_for_vendor(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        value: u32,
        gpu_vendor: Option<&str>,
    ) -> Result<()> {
        crate::executor::reg_mutator::set_dword_for_vendor(hive, path, name, value, gpu_vendor)
    }

    fn reg_delete_value_for_vendor(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        gpu_vendor: Option<&str>,
    ) -> Result<()> {
        crate::executor::reg_mutator::delete_value_for_vendor(hive, path, name, gpu_vendor)
    }

    fn reg_get_string(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        gpu_vendor: Option<&str>,
    ) -> Option<RegStringValue> {
        crate::scanner::registry_scanner::get_string_for_vendor(hive, path, name, gpu_vendor)
    }

    fn reg_set_string(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        value: &str,
        expand_sz: bool,
        gpu_vendor: Option<&str>,
    ) -> Result<()> {
        crate::executor::reg_mutator::set_string_for_vendor(
            hive, path, name, value, expand_sz, gpu_vendor,
        )
    }

    fn reg_get_binary(&self, hive: &str, path: &str, name: &str) -> Option<Vec<u8>> {
        crate::scanner::registry_scanner::get_binary(hive, path, name)
    }

    fn reg_set_binary(&self, hive: &str, path: &str, name: &str, bytes: &[u8]) -> Result<()> {
        crate::executor::reg_mutator::set_binary(hive, path, name, bytes)
    }

    fn reg_get_raw(&self, hive: &str, path: &str, name: &str) -> Option<RegRawSnapshot> {
        crate::scanner::registry_scanner::get_raw(hive, path, name)
    }

    fn reg_set_raw(&self, hive: &str, path: &str, name: &str, raw: &RegRawSnapshot) -> Result<()> {
        crate::executor::reg_mutator::set_raw(hive, path, name, raw)
    }

    fn reg_key_exists(&self, hive: &str, path: &str) -> bool {
        crate::scanner::registry_scanner::key_exists(hive, path)
    }

    fn reg_snapshot_tree(&self, hive: &str, path: &str) -> Result<Option<RegTreeSnapshot>> {
        crate::scanner::registry_scanner::snapshot_tree(hive, path)
    }

    fn reg_delete_tree(&self, hive: &str, path: &str) -> Result<()> {
        crate::executor::reg_mutator::delete_tree(hive, path)
    }

    fn reg_restore_tree(&self, hive: &str, path: &str, snapshot: &RegTreeSnapshot) -> Result<()> {
        crate::executor::reg_mutator::restore_tree(hive, path, snapshot)
    }

    fn reg_resolve_paths(
        &self,
        hive: &str,
        path: &str,
        gpu_vendor: Option<&str>,
        delete_mode: bool,
    ) -> Result<Vec<String>> {
        crate::scanner::registry_scanner::resolve_target_paths(hive, path, gpu_vendor, delete_mode)
            .map(|(_, paths)| paths)
    }

    fn reg_read_denied(&self, hive: &str, path: &str) -> bool {
        let Ok(root) = crate::scanner::registry_scanner::resolve_hive(hive) else {
            return false;
        };
        matches!(
            crate::scanner::registry_scanner::open_subkey_read_64(&root, path),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied
        )
    }

    fn reg_set_dword_literal(&self, hive: &str, path: &str, name: &str, value: u32) -> Result<()> {
        crate::executor::reg_mutator::set_dword_literal(hive, path, name, value)
    }

    fn reg_set_string_literal(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        value: &str,
        expand_sz: bool,
    ) -> Result<()> {
        crate::executor::reg_mutator::set_string_literal(hive, path, name, value, expand_sz)
    }

    fn reg_delete_value_literal(&self, hive: &str, path: &str, name: &str) -> Result<()> {
        crate::executor::reg_mutator::delete_value_literal(hive, path, name)
    }

    fn reg_delete_key_if_empty(&self, hive: &str, path: &str) -> Result<()> {
        crate::executor::reg_mutator::delete_key_if_empty(hive, path)
    }

    fn total_physical_ram_kb(&self) -> u64 {
        sys_inventory::total_physical_ram_kb()
    }

    fn logical_core_count(&self) -> u32 {
        // 0 = unknown; never guessed (dynamic DWORD tweaks refuse to write when unknown).
        std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(0)
    }

    fn detect_platform_security(&self) -> PlatformSecurityInfo {
        sys_inventory::detect_platform_security_info()
    }

    fn get_active_power_scheme(&self) -> Result<String> {
        power::get_active_power_scheme()
    }

    fn list_power_schemes(&self) -> Vec<PowerSchemeInfo> {
        power::list_power_schemes()
    }

    fn set_active_power_scheme(&self, scheme_guid: &str) -> Result<()> {
        power::set_active_power_scheme(scheme_guid)
    }

    fn create_and_activate_performance_plan(&self) -> Result<String> {
        power::create_and_activate_performance_plan()
    }

    fn read_power_setting_index(
        &self,
        scheme_guid: Option<&str>,
        subgroup_guid: &str,
        setting_guid: &str,
    ) -> Result<(u32, u32)> {
        power::read_power_setting_index(scheme_guid, subgroup_guid, setting_guid)
    }

    fn read_power_setting_exact(
        &self,
        scheme_guid: Option<&str>,
        subgroup_guid: &str,
        setting_guid: &str,
    ) -> Result<(Option<u32>, Option<u32>)> {
        power::read_power_setting_exact(scheme_guid, subgroup_guid, setting_guid)
    }

    fn power_setting_info(&self, subgroup_guid: &str, setting_guid: &str) -> power::PowerSettingInfo {
        power::power_setting_info(subgroup_guid, setting_guid)
    }

    fn power_setting_default(
        &self,
        scheme_guid: &str,
        subgroup_guid: &str,
        setting_guid: &str,
    ) -> Option<(u32, u32)> {
        power::read_power_setting_default(scheme_guid, subgroup_guid, setting_guid).ok()
    }

    fn power_capabilities(&self) -> Option<power::PowerCapabilities> {
        power::query_power_capabilities()
    }

    fn hkcu_is_session_user(&self) -> Option<bool> {
        crate::core::elevation::is_session_user()
    }

    fn read_dns_state(&self, guid: Option<&str>) -> Result<crate::tools::dns_config::DnsState> {
        crate::tools::dns_config::read(guid)
    }

    fn write_dns_servers(&self, guid: &str, v4: &[String], v6: &[String]) -> Result<()> {
        crate::tools::dns_config::write_servers(guid, v4, v6)
    }

    fn write_doh_server(
        &self,
        ip: &str,
        doh: Option<&crate::tools::dns_config::DohServer>,
    ) -> Result<()> {
        crate::tools::dns_config::write_doh(ip, doh)
    }

    fn test_dns_lookup(&self) -> bool {
        crate::tools::dns_config::lookup_works()
    }

    fn system_protection(&self) -> Option<bool> {
        crate::backup::restore_point::protection_enabled()
    }

    fn set_system_protection(&self, on: bool) -> Result<()> {
        crate::backup::restore_point::set_protection(on)
    }

    fn is_remote_session(&self) -> bool {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};
        // SAFETY: GetSystemMetrics has no preconditions.
        unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
    }

    fn service_dependents(&self, services: &[&str]) -> HashMap<String, Vec<String>> {
        crate::scanner::service_scanner::dependents(services)
    }

    fn write_power_setting_index(
        &self,
        scheme_guid: Option<&str>,
        subgroup_guid: &str,
        setting_guid: &str,
        ac: Option<u32>,
        dc: Option<u32>,
        unhide: bool,
    ) -> Result<()> {
        power::write_power_setting_index(scheme_guid, subgroup_guid, setting_guid, ac, dc, unhide)
    }

    fn query_hibernation_status(&self) -> HibernationStatus {
        power::query_hibernation_and_standby()
    }

    fn set_hibernation_enabled(&self, enable: bool) -> Result<HibernationStatus> {
        power::set_hibernation_enabled(enable)
    }

    fn set_usb_root_hub_power_saving(&self, disable_power_saving: bool) -> Result<usize> {
        power::set_usb_root_hub_power_saving(disable_power_saving)
    }

    fn get_service_start_type(&self, service_name: &str) -> Option<u32> {
        crate::scanner::service_scanner::get_service_start_type(service_name)
    }

    fn probe_service_start(&self, service_name: &str) -> crate::scanner::service_scanner::ServiceStart {
        crate::scanner::service_scanner::probe_service_start_type(service_name)
    }

    fn set_service_start_type(&self, service_name: &str, start_type: u32) -> Result<()> {
        crate::executor::svc_mutator::set_service_start_type(service_name, start_type)
    }

    fn load_task_cache(&self) -> TaskCache {
        TaskCache::load()
    }

    fn get_task_enabled(&self, task_path: &str) -> Option<bool> {
        crate::scanner::task_scanner::get_task_enabled(task_path)
    }

    fn set_scheduled_task_enabled(&self, task_path: &str, enable: bool) -> Result<()> {
        crate::executor::ps_runner::set_scheduled_task_enabled(task_path, enable)
    }

    fn load_appx_cache(&self) -> AppxCache {
        AppxCache::load()
    }

    fn remove_appx_package(&self, package_family: &str) -> Result<()> {
        crate::executor::ps_runner::remove_appx_package(package_family)
    }

    fn read_hosts_file(&self) -> Option<String> {
        std::fs::read_to_string(crate::executor::ps_runner::hosts_file_path()).ok()
    }

    fn hosts_file_exists(&self) -> bool {
        crate::executor::ps_runner::hosts_file_path().exists()
    }

    fn usb_hub_power_keys(&self) -> Vec<String> {
        power::usb_root_hub_parameter_keys()
    }

    fn write_hosts_file(&self, content: &str) -> Result<()> {
        crate::executor::ps_runner::write_hosts_file_raw(content)
    }

    fn block_telemetry_hosts(&self, hosts: &[&str]) -> Result<usize> {
        crate::executor::ps_runner::block_telemetry_hosts(hosts)
    }

    fn list_restore_points(&self) -> Result<Vec<RestorePoint>> {
        restore_point::list_restore_points()
    }

    fn create_restore_point(&self, description: &str) -> Result<()> {
        restore_point::create_restore_point(description)
    }

    fn detect_cpu(&self) -> CpuInfo {
        CpuInfo::detect()
    }

    fn detect_gpus(&self) -> Vec<DetectedGpu> {
        gpu::detect_gpus()
    }

    fn set_gpu_msi_mode(
        &self,
        pnp_instance_id: &str,
        enable: bool,
        priority: u32,
    ) -> std::io::Result<()> {
        gpu::set_gpu_msi_mode(pnp_instance_id, enable, priority)
    }

    fn is_hags_enabled(&self) -> bool {
        gpu::is_hags_enabled()
    }

    fn set_hags(&self, enable: bool) -> std::io::Result<()> {
        gpu::set_hags(enable)
    }

    fn is_mpo_disabled(&self) -> bool {
        gpu::is_mpo_disabled()
    }

    fn set_mpo_disabled(&self, disable: bool) -> std::io::Result<()> {
        gpu::set_mpo_disabled(disable)
    }

    fn detect_core_parking(&self) -> CoreParkingState {
        CoreParkingState::detect()
    }

    fn detect_core_parking_sampled(&self) -> CoreParkingState {
        CoreParkingState::detect_sampled()
    }

    fn unpark_all_cores(&self) -> Result<()> {
        parking::unpark_all_cores()
    }

    fn restore_stock_parking(&self) -> Result<()> {
        parking::restore_stock_parking()
    }

    fn capture_parking_snapshot(&self) -> Result<parking::ParkingSnapshot> {
        parking::capture_parking_snapshot()
    }

    fn get_power_overlay(&self) -> Result<String> {
        crate::modes::thermal_modes::real_get_power_overlay()
    }

    fn set_power_overlay(&self, guid: &str) -> Result<()> {
        crate::modes::thermal_modes::real_set_power_overlay(guid)
    }

    fn gpu_power_limits(&self) -> Result<crate::modes::thermal_modes::GpuPowerLimits> {
        crate::modes::thermal_modes::real_gpu_power_limits()
    }

    fn set_gpu_power_limit(&self, watts: u32) -> Result<()> {
        crate::modes::thermal_modes::real_set_gpu_power_limit(watts)
    }

    fn vendor_fan_control(&self) -> Option<crate::modes::thermal_modes::VendorFan> {
        crate::modes::thermal_modes::real_vendor_fan_control()
    }

    fn set_vendor_fan_mode(
        &self,
        kind: crate::modes::thermal_modes::VendorKind,
        mode: u32,
    ) -> Result<()> {
        crate::modes::thermal_modes::real_set_vendor_fan_mode(kind, mode)
    }

    fn gpu_fan_control(&self) -> Option<Option<u32>> {
        crate::hardware::nvml::fan_control()
    }

    fn set_gpu_fan(&self, pct: Option<u32>) -> Result<()> {
        crate::hardware::nvml::set_fan(pct)
    }

    fn auto_mode_probe(&self) -> (Option<f32>, Option<f32>) {
        (crate::hardware::thermal::read_cpu_temp(), crate::hardware::thermal::read_gpu_load())
    }

    fn read_clocks(&self) -> crate::hardware::clocks::Clocks {
        crate::hardware::thermal::read_clocks()
    }

    fn apply_parking_snapshot(&self, snap: &parking::ParkingSnapshot) -> Result<()> {
        parking::apply_parking_snapshot(snap)
    }

    fn capture_latency(&self) -> LatencySnapshot {
        LatencySnapshot::capture()
    }

    fn boot_records(&self) -> Vec<crate::tools::prove::BootRecord> {
        let out = crate::core::process::SilentCommand::new("wevtutil")
            .args([
                "qe",
                "Microsoft-Windows-Diagnostics-Performance/Operational",
                "/q:*[System[(EventID=100)]]",
                "/c:30",
                "/rd:true",
                "/f:xml",
            ])
            .timeout(std::time::Duration::from_secs(20))
            .output();
        match out {
            Ok(o) if o.status.success() => crate::tools::prove::parse_boot_records(&String::from_utf8_lossy(&o.stdout)),
            _ => Vec::new(),
        }
    }

    fn run_latency_benchmark(&self, stage: &str) -> LatencyBenchmarkSnapshot {
        net_latency::run_full_latency_benchmark(stage)
    }

    fn create_metrics_sampler(&self, max_history: usize) -> Box<dyn MetricsSampler> {
        Box::new(SystemMonitor::new(max_history))
    }

    fn scan_clean_targets(&self) -> Vec<CleanTargetScan> {
        crate::tools::cleaner::scan_all_clean_targets()
    }

    fn execute_clean_targets(&self, kinds: &[CleanTargetKind]) -> Result<CleanExecutionReport> {
        crate::tools::cleaner::execute_clean_targets(kinds)
    }

    fn list_installed_appx_detailed(&self) -> Vec<InstalledAppxPackage> {
        let cache = AppxCache::load();
        features_apps::list_installed_appx_from_cache(&cache)
    }

    fn remove_appx_batch(&self, families: &[String], remove_provisioned: bool) -> Result<usize> {
        features_apps::remove_appx_batch(families, remove_provisioned)
    }

    fn list_optional_features(&self) -> Result<Vec<WindowsOptionalFeature>> {
        if !self.is_elevated() {
            return Err(WinBlastError::ElevationRequired(
                "Optional feature scan requires Administrator privileges".to_string(),
            ));
        }
        features_apps::list_optional_features()
    }

    fn set_optional_feature(
        &self,
        name: &str,
        kind: OptionalFeatureKind,
        enable: bool,
    ) -> Result<FeatureInstallState> {
        features_apps::set_optional_feature(name, kind, enable)
    }

    fn check_onedrive_kfm_active(&self) -> Option<String> {
        features_apps::check_onedrive_kfm_active()
    }

    fn run_trim_all(&self) -> Result<String> {
        crate::hardware::disks::DiskSubsystemReport::run_trim_all().map_err(WinBlastError::Hardware)
    }

    fn uninstall_onedrive_safe(&self) -> Result<String> {
        features_apps::uninstall_onedrive_safe()
    }

    fn remove_edge_preserve_webview2(&self) -> Result<String> {
        features_apps::remove_edge_preserve_webview2()
    }

    fn winget_install_package(&self, package_id: &str) -> Result<String> {
        features_apps::winget_install_package(package_id)
    }

    fn list_startup_entries(&self) -> Result<Vec<StartupEntry>> {
        startup::list_startup_entries()
    }

    fn set_startup_entry_enabled(&self, entry: &StartupEntry, enable: bool) -> Result<()> {
        startup::set_startup_entry_enabled(entry, enable)
    }

    fn set_startup_entry_enabled_by_id(&self, id: &str, enable: bool) -> Result<()> {
        startup::set_startup_entry_enabled_by_id(id, enable)
    }

    fn list_live_services(&self) -> Result<Vec<LiveServiceInfo>> {
        startup::list_live_services()
    }

    fn list_live_tasks(&self) -> Vec<LiveScheduledTaskInfo> {
        let cache = TaskCache::load();
        startup::list_live_tasks_from_cache(&cache)
    }

    fn run_scheduled_task(&self, task_path: &str) -> Result<()> {
        startup::run_scheduled_task(task_path)
    }

    fn restart_explorer_safely(&self) -> Result<String> {
        explorer_ctrl::restart_explorer_safely()
    }

    fn broadcast_shell_settings_changed(&self) {
        explorer_ctrl::broadcast_shell_settings_changed();
    }

    fn run_live_step(&self, step: &crate::executor::live_effect::LiveStep) -> Result<()> {
        crate::executor::live_steps::run(step)
    }

    fn service_keeps_running(&self, service_name: &str) -> bool {
        crate::executor::svc_mutator::keeps_running(service_name)
    }

    fn explorer_is_copying(&self) -> bool {
        explorer_ctrl::file_operation_running()
    }

    fn request_system_reboot(&self) -> Result<()> {
        explorer_ctrl::request_system_reboot()
    }

    fn install_layout(&self) -> Option<crate::tools::installer::InstallLayout> {
        Some(crate::tools::installer::InstallLayout {
            exe: crate::core::install::installed_exe()?,
            shortcut: crate::core::install::start_menu_shortcut()?,
            data_dir: self.default_ledger_path().parent()?.to_path_buf(),
            // Known folder, not %LOCALAPPDATA%: whoever started the process sets the environment.
            settings_dir: crate::core::process::known_local_app_data_dir().map(|d| d.join("WinBlast0")),
            park: std::env::temp_dir(),
        })
    }

    fn install_program_file(&self, from: &std::path::Path, to: &std::path::Path) -> Result<()> {
        crate::core::install::install_program(from, to).map_err(WinBlastError::Install)
    }

    fn create_shortcut(&self, link: &std::path::Path, target: &std::path::Path, description: &str) -> Result<()> {
        crate::core::install::create_shortcut(link, target, description).map_err(WinBlastError::Install)
    }

    fn remove_path(&self, path: &std::path::Path) -> Result<crate::core::install::Removal> {
        crate::core::install::remove_path(path, &std::env::temp_dir()).map_err(WinBlastError::Install)
    }

    fn remove_startup_tasks(&self) -> Result<usize> {
        crate::core::autostart::remove_all_tasks().map_err(WinBlastError::Install)
    }
}

pub(crate) use crate::hardware::power::is_unsupported_power_guid_error;

/// Cached `SystemBackend` wrapper used by `run_full_scan_with` to load `TaskCache` / `AppxCache` at most once.
pub(crate) struct CachedScanBackend<'a> {
    inner: &'a dyn SystemBackend,
    task_cache: OnceLock<TaskCache>,
    appx_cache: OnceLock<AppxCache>,
    optional_features: OnceLock<std::result::Result<Vec<WindowsOptionalFeature>, String>>,
    gpu_vendors: OnceLock<Vec<GpuVendor>>,
}

impl<'a> CachedScanBackend<'a> {
    pub(crate) fn new(inner: &'a dyn SystemBackend) -> Self {
        Self {
            inner,
            task_cache: OnceLock::new(),
            appx_cache: OnceLock::new(),
            optional_features: OnceLock::new(),
            gpu_vendors: OnceLock::new(),
        }
    }

    pub(crate) fn tasks(&self) -> &TaskCache {
        self.task_cache.get_or_init(|| self.inner.load_task_cache())
    }

    pub(crate) fn appx(&self) -> &AppxCache {
        self.appx_cache.get_or_init(|| self.inner.load_appx_cache())
    }

    pub(crate) fn optional_features(&self) -> std::result::Result<&[WindowsOptionalFeature], &str> {
        match self.optional_features.get_or_init(|| {
            self.inner
                .list_optional_features()
                .map_err(|e| e.to_string())
        }) {
            Ok(v) => Ok(v.as_slice()),
            Err(e) => Err(e.as_str()),
        }
    }

    pub(crate) fn gpu_vendors(&self) -> &[GpuVendor] {
        self.gpu_vendors.get_or_init(|| {
            self.inner
                .detect_gpus()
                .into_iter()
                .map(|g| g.vendor)
                .collect()
        })
    }

    pub(crate) fn inner(&self) -> &'a dyn SystemBackend {
        self.inner
    }
}

// =============================================================================
// Isolated Parallel-Safe Sandbox Test Environment (`SandboxEnv`)
// =============================================================================

/// Operations recorded inside `SandboxEnv` for deterministic E2E assertions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxOp {
    RegSet {
        hive: String,
        path: String,
        name: String,
        value: u32,
    },
    RegSetString {
        hive: String,
        path: String,
        name: String,
        value: String,
        expand_sz: bool,
    },
    RegSetBinary {
        hive: String,
        path: String,
        name: String,
        len: usize,
    },
    RegDelete {
        hive: String,
        path: String,
        name: String,
    },
    RegDeleteTree {
        hive: String,
        path: String,
    },
    PowerCfgSet {
        scheme: String,
        subgroup: String,
        setting: String,
        ac: Option<u32>,
        dc: Option<u32>,
    },
    ServiceSet {
        name: String,
        start_type: u32,
    },
    TaskSet {
        path: String,
        enable: bool,
    },
    AppxRemove {
        family: String,
    },
    FeatureSet {
        name: String,
        kind: OptionalFeatureKind,
        enable: bool,
    },
    CleanExecuted {
        targets: usize,
        freed_bytes: u64,
    },
    StartupToggled {
        id: String,
        enable: bool,
    },
    ExplorerRestarted,
    SettingsBroadcast,
    Live(crate::executor::live_effect::LiveStep),
    RebootRequested,
    BlockHosts {
        added: usize,
    },
    GpuMsi {
        pnp_id: String,
        enable: bool,
        priority: u32,
    },
    SetHags(bool),
    SetMpo(bool),
    UnparkCores,
    RestoreParking,
    CreateRestorePoint(String),
    /// RAM cleaner: one system-wide area emptied.
    RamArea(crate::core::ram::MemoryArea),
    /// RAM cleaner: one program's working set emptied.
    RamTrim(u32),
}

/// Auto-cleaning ephemeral directory backing sandbox SQLite ledgers and `.wb0` profiles.
#[derive(Debug)]
pub struct SandboxTempDir {
    pub path: PathBuf,
}

impl SandboxTempDir {
    pub fn new() -> Self {
        let path = std::env::temp_dir().join(format!("winblast0_sbx_{}", Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&path);
        Self { path }
    }
}

impl Default for SandboxTempDir {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for SandboxTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// RAM cleaner fake inside [`SandboxState`]: lists in bytes that move like Windows moves them
/// (trimmed pages go to the modified and standby lists, a purge frees the standby list).
#[derive(Debug, Clone)]
pub struct SandboxRam {
    pub total: u64,
    pub available: u64,
    pub standby: u64,
    pub standby_low: u64,
    pub modified: u64,
    pub file_cache: u64,
    pub processes: Vec<crate::core::ram::ProcessMemory>,
    pub foreground: Option<u32>,
    pub unsupported: Vec<crate::core::ram::MemoryArea>,
    /// As without administrator rights: the lists cannot be read or emptied.
    pub no_privilege: bool,
    pub facts: crate::core::ram::RamFacts,
    /// Process ids whose working set was emptied, in order.
    pub trimmed: Vec<u32>,
}

impl Default for SandboxRam {
    fn default() -> Self {
        use crate::core::ram::{MemoryModule, PageFile, ProcessMemory, RamFacts};
        const MB: u64 = 1024 * 1024;
        let p = |pid: u32, name: &str, path: Option<&str>, ws_mb: u64| ProcessMemory {
            pid,
            name: name.into(),
            exe_path: path.map(str::to_string),
            private_bytes: ws_mb * MB + 50 * MB,
            working_set: ws_mb * MB,
            private_working_set: Some(ws_mb * MB * 3 / 4),
        };
        Self {
            total: 8 * 1024 * MB,
            available: 900 * MB,
            standby: 2048 * MB,
            standby_low: 300 * MB,
            modified: 200 * MB,
            file_cache: 400 * MB,
            processes: vec![
                p(4, "System", None, 1),
                p(500, "csrss.exe", Some(r"C:\Windows\System32\csrss.exe"), 6),
                p(900, "explorer.exe", Some(r"C:\Windows\explorer.exe"), 120),
                p(1200, "chrome.exe", Some(r"C:\Program Files\Google\Chrome\Application\chrome.exe"), 640),
                p(1300, "game.exe", Some(r"C:\Games\Game\game.exe"), 3000),
                p(1301, "game.exe", Some(r"C:\Users\Public\Downloads\game.exe"), 90),
                p(1400, "EasyAntiCheat.exe", Some(r"C:\Program Files (x86)\EasyAntiCheat\EasyAntiCheat.exe"), 30),
                p(1500, "notepad.exe", Some(r"C:\Windows\System32\notepad.exe"), 20),
            ],
            foreground: Some(1500),
            unsupported: Vec::new(),
            no_privilege: false,
            facts: RamFacts {
                modules: Some(vec![MemoryModule { rated_mts: Some(3200), configured_mts: Some(2133) }]),
                slots: Some(2),
                page_files: Some(vec![PageFile { name: r"C:\pagefile.sys".into(), allocated_mb: 4096 }]),
                total_ram_mb: Some(8192),
                compression: Some(true),
            },
            trimmed: Vec::new(),
        }
    }
}

impl SandboxRam {
    pub fn snapshot(&self) -> crate::core::ram::MemorySnapshot {
        let lists = !self.no_privilege;
        crate::core::ram::MemorySnapshot {
            total: Some(self.total),
            available: Some(self.available),
            standby: lists.then_some(self.standby),
            standby_low: lists.then_some(self.standby_low),
            modified: lists.then_some(self.modified),
            file_cache: Some(self.file_cache),
            lists_note: (!lists).then(|| "needs administrator rights".to_string()),
        }
    }

    pub fn run_area(&mut self, area: crate::core::ram::MemoryArea) -> crate::core::ram::AreaRun {
        use crate::core::ram::{AreaRun, MemoryArea};
        if self.unsupported.contains(&area) {
            return AreaRun::Unsupported("not supported by this Windows (sandbox)".into());
        }
        if self.no_privilege {
            return AreaRun::NoPrivilege("needs administrator rights".into());
        }
        match area {
            MemoryArea::WorkingSet => return AreaRun::Failed("the working set is trimmed per program".into()),
            MemoryArea::StandbyList => {
                self.available += self.standby;
                self.standby = 0;
                self.standby_low = 0;
            }
            MemoryArea::StandbyLowPriority => {
                self.available += self.standby_low;
                self.standby -= self.standby_low;
                self.standby_low = 0;
            }
            MemoryArea::ModifiedList => {
                self.standby += self.modified;
                self.modified = 0;
            }
            MemoryArea::SystemFileCache => {
                self.standby += self.file_cache;
                self.file_cache = 0;
            }
            MemoryArea::CombinePages => {
                self.available += 16 * 4096;
                return AreaRun::Done { pages_combined: Some(16) };
            }
        }
        AreaRun::Done { pages_combined: None }
    }

    pub fn trim(&mut self, pid: u32, exe_path: Option<&str>) -> std::result::Result<(), String> {
        if self.no_privilege {
            return Err("access denied".into());
        }
        let p = self
            .processes
            .iter_mut()
            .find(|p| p.pid == pid)
            .ok_or_else(|| format!("process {pid} is not running"))?;
        if let Some(want) = exe_path {
            if !p.exe_path.as_deref().is_some_and(|have| have.eq_ignore_ascii_case(want)) {
                return Err("the process id now belongs to another program".into());
            }
        }
        let private = p.private_working_set.unwrap_or(0);
        self.modified += private;
        self.standby += p.working_set - private;
        p.working_set = 0;
        p.private_working_set = Some(0);
        self.trimmed.push(pid);
        Ok(())
    }
}

/// Mutable state container inside [`SandboxEnv`].
#[derive(Debug, Clone)]
pub struct SandboxState {
    /// Lower-case names of services that ignore a stop request.
    pub stubborn_services: HashSet<String>,
    pub explorer_copying: bool,
    /// Whether the simulated process runs as the signed-in user.
    pub session_user: Option<bool>,
    pub remote_session: bool,
    pub dns: Option<crate::tools::dns_config::DnsState>,
    pub dns_ignores_writes: bool,
    pub dns_lookup_fails: bool,
    pub system_protection: Option<bool>,
    /// Lower-case service name -> services that need it.
    pub service_dependents: HashMap<String, Vec<String>>,
    pub power_caps: Option<power::PowerCapabilities>,
    /// Setting GUID -> factory default.
    pub power_defaults: HashMap<String, (u32, u32)>,
    /// Setting GUID -> allowed values.
    pub power_infos: HashMap<String, power::PowerSettingInfo>,
    /// Setting GUID -> (AC unreadable, DC unreadable).
    pub power_unreadable: HashMap<String, (bool, bool)>,
    pub monitor_stores: Vec<String>,
    pub connected_monitors: Vec<String>,
    /// Values whose DWORD writes "succeed" without effect, as under Tamper Protection.
    pub ignored_writes: HashSet<(String, String, String)>,
    pub elevated: bool,
    pub os_info: WindowsInfo,
    pub registry: HashMap<(String, String, String), u32>,
    pub reg_strings: HashMap<(String, String, String), RegStringValue>,
    pub reg_binaries: HashMap<(String, String, String), Vec<u8>>,
    pub reg_raw: HashMap<(String, String, String), RegRawSnapshot>,
    pub reg_trees: HashMap<(String, String), RegTreeSnapshot>,
    pub active_power_scheme: String,
    pub power_overlay: String,
    pub gpu_power: Option<crate::modes::thermal_modes::GpuPowerLimits>,
    pub vendor_fan: Option<crate::modes::thermal_modes::VendorFan>,
    /// See [`SystemBackend::gpu_fan_control`].
    pub gpu_fan: Option<Option<u32>>,
    /// See [`SystemBackend::auto_mode_probe`].
    pub auto_probe: (Option<f32>, Option<f32>),
    /// See [`SystemBackend::read_clocks`].
    pub clocks: crate::hardware::clocks::Clocks,
    pub thermal_snapshot: crate::hardware::thermal::SystemThermalSnapshot,
    pub power_schemes: Vec<PowerSchemeInfo>,
    pub power_settings: HashMap<(String, String, String), (u32, u32)>,
    pub total_ram_kb: u64,
    pub logical_cores: u32,
    pub hibernation: HibernationStatus,
    pub platform_security: PlatformSecurityInfo,
    pub clean_targets: Vec<CleanTargetScan>,
    pub optional_features: Vec<WindowsOptionalFeature>,
    pub startup_entries: Vec<StartupEntry>,
    pub live_services: Vec<LiveServiceInfo>,
    pub onedrive_kfm_path: Option<String>,
    pub services: HashMap<String, u32>,
    pub tasks: HashMap<String, bool>,
    pub appx_packages: HashSet<String>,
    pub hosts_content: String,
    pub cpu_info: CpuInfo,
    pub gpus: Vec<DetectedGpu>,
    pub hags_enabled: bool,
    pub mpo_disabled: bool,
    pub core_parking: CoreParkingState,
    pub restore_points: Vec<RestorePoint>,
    pub metrics_samples: VecDeque<SystemMetrics>,
    pub latency_snapshot: LatencySnapshot,
    /// Recorded Windows starts (`boot_records`); empty = the log could not be read.
    pub boot_records: Vec<crate::tools::prove::BootRecord>,
    pub latency_benchmark_before: LatencyBenchmarkSnapshot,
    pub latency_benchmark_after: LatencyBenchmarkSnapshot,
    /// Optional forced error returned on the next mutation (tests UI deadlock/rollback recovery).
    pub inject_next_error: Option<String>,
    /// Audit trail of every mutation executed in the sandbox.
    pub ops: Vec<SandboxOp>,
    /// Install and uninstall of WinBlast itself (real files under the sandbox folder).
    pub install: SandboxInstall,
    /// RAM cleaner fake: memory lists, programs, unsupported areas.
    pub ram: SandboxRam,
}

/// Sandbox side of [`SystemBackend::install_layout`] and the calls after it.
#[derive(Debug, Clone, Default)]
pub struct SandboxInstall {
    /// Program files that pass the signature check (every other file is refused).
    pub signed: HashSet<PathBuf>,
    /// Start-up tasks that exist (of any account).
    pub startup_tasks: usize,
    /// Files Windows would not delete now (the running program, a file held open).
    pub in_use: HashSet<PathBuf>,
    /// Paths Windows deletes at the next restart.
    pub at_restart: Vec<PathBuf>,
}

impl Default for SandboxState {
    fn default() -> Self {
        let mut cores = Vec::new();
        for i in 0..8 {
            cores.push(CoreStatus {
                core_index: i,
                is_parked: i >= 4,
                usage_pct: if i < 4 { 24.5 + i as f32 * 5.0 } else { 0.0 },
                core_type_label: if i < 4 {
                    "P-Core".to_string()
                } else {
                    "E-Core".to_string()
                },
            });
        }

        let clean_targets: Vec<CleanTargetScan> = CleanTargetKind::ALL
            .iter()
            .enumerate()
            .map(|(idx, &kind)| CleanTargetScan {
                kind,
                paths: vec![format!("C:\\Sandbox\\{}", kind.id_key())],
                reclaimable_bytes: ((idx as u64) + 1) * 12_500_000,
                file_count: ((idx as u64) + 1) * 35,
                selected: kind.default_selected(),
                requires_elevation: matches!(
                    kind,
                    CleanTargetKind::WindowsTemp
                        | CleanTargetKind::WindowsUpdateCache
                        | CleanTargetKind::DeliveryOptimizationCache
                        | CleanTargetKind::WerAndCrashDumps
                        | CleanTargetKind::Prefetch
                ),
                last_error: None,
            })
            .collect();

        let optional_features: Vec<WindowsOptionalFeature> =
            features_apps::curated_windows_features_meta()
                .into_iter()
                .map(
                    |(name, display, desc, kind, bloat)| WindowsOptionalFeature {
                        name: name.to_string(),
                        display_name: display.to_string(),
                        description: desc.to_string(),
                        kind,
                        state: if bloat {
                            FeatureInstallState::Enabled
                        } else {
                            FeatureInstallState::Disabled
                        },
                        is_curated_bloat: bloat,
                    },
                )
                .collect();

        Self {
            stubborn_services: HashSet::new(),
            explorer_copying: false,
            elevated: true,
            os_info: WindowsInfo {
                build_number: 26100,
                display_version: "24H2".to_string(),
                edition: "Pro".to_string(),
                is_win11: true,
            },
            registry: HashMap::new(),
            reg_strings: HashMap::new(),
            reg_binaries: HashMap::new(),
            reg_raw: HashMap::new(),
            reg_trees: HashMap::new(),
            active_power_scheme: "381b4222-f694-41f0-9685-ff5bb260df2e".to_string(),
            power_overlay: crate::modes::thermal_modes::OVERLAY_BALANCED.to_string(),
            session_user: Some(true),
            remote_session: false,
            dns: Some(crate::tools::dns_config::DnsState {
                guid: "{00000000-0000-0000-0000-000000000001}".into(),
                alias: "Ethernet".into(),
                doh_supported: true,
                doh: [("1.1.1.1", "https://cloudflare-dns.com/dns-query"), ("1.0.0.1", "https://cloudflare-dns.com/dns-query")]
                    .into_iter()
                    .map(|(ip, t)| {
                        let d = crate::tools::dns_config::DohServer { template: t.into(), fallback: false, auto: false };
                        (ip.to_string(), d)
                    })
                    .collect(),
                ..Default::default()
            }),
            dns_ignores_writes: false,
            dns_lookup_fails: false,
            system_protection: Some(true),
            service_dependents: HashMap::new(),
            power_caps: Some(power::PowerCapabilities {
                battery: true,
                lid: true,
                power_button: true,
                sleep_button: true,
                sleep: true,
                s3: true,
                hibernate: true,
            }),
            power_defaults: HashMap::new(),
            power_infos: HashMap::new(),
            power_unreadable: HashMap::new(),
            monitor_stores: Vec::new(),
            connected_monitors: Vec::new(),
            ignored_writes: HashSet::new(),
            gpu_power: Some(crate::modes::thermal_modes::GpuPowerLimits {
                min_w: 100.0,
                default_w: 200.0,
                max_w: 250.0,
                current_w: 200.0,
            }),
            vendor_fan: None,
            gpu_fan: None,
            auto_probe: (None, None),
            clocks: Default::default(),
            thermal_snapshot: Default::default(),
            power_schemes: vec![
                PowerSchemeInfo {
                    guid: "381b4222-f694-41f0-9685-ff5bb260df2e".to_string(),
                    friendly_name: "Balanced".to_string(),
                    is_active: true,
                },
                PowerSchemeInfo {
                    guid: "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c".to_string(),
                    friendly_name: "High Performance".to_string(),
                    is_active: false,
                },
            ],
            // Parking thresholds of the active (Balanced) plan, matching `core_parking` below, so a
            // fail-closed snapshot can be taken exactly as on a real system.
            power_settings: {
                let scheme = "381b4222-f694-41f0-9685-ff5bb260df2e".to_string();
                let sub = parking::SUB_PROCESSOR.to_string();
                [
                    (parking::CPMINCORES, (50, 10)),
                    (parking::CPMAXCORES, (100, 100)),
                    (parking::CPMINCORES1, (50, 10)),
                    (parking::CPMAXCORES1, (100, 100)),
                ]
                .into_iter()
                .map(|(set, v)| ((scheme.clone(), sub.clone(), set.to_string()), v))
                .collect()
            },
            total_ram_kb: 33_554_432,
            logical_cores: 8,
            hibernation: HibernationStatus {
                hibernation_enabled: true,
                hiberfile_present: true,
                fast_startup_enabled: true,
                modern_standby_s0ix: false,
            },
            platform_security: PlatformSecurityInfo {
                firmware_mode: "UEFI".to_string(),
                secure_boot_enabled: Some(true),
                vbs_enabled: true,
                hvci_enabled: true,
                motherboard: "Sandbox Reference Board Z790".to_string(),
                bios_version: "1.40".to_string(),
                total_physical_ram_kb: 33_554_432,
                ram_summary: "32 GB DDR5 @ 6000 MT/s (2 DIMMs)".to_string(),
                ram_dimms: vec![
                    RamDimmInfo {
                        locator: "DIMM_A1".to_string(),
                        manufacturer: "Micron".to_string(),
                        ddr_type: "DDR5".to_string(),
                        speed_mts: 6000,
                        capacity_mb: 16384,
                    },
                    RamDimmInfo {
                        locator: "DIMM_B1".to_string(),
                        manufacturer: "Micron".to_string(),
                        ddr_type: "DDR5".to_string(),
                        speed_mts: 6000,
                        capacity_mb: 16384,
                    },
                ],
                volumes: vec![StorageVolumeInfo {
                    drive_letter: "C:".to_string(),
                    label: "Windows".to_string(),
                    file_system: "NTFS".to_string(),
                    total_gb: 930.5,
                    free_gb: 512.0,
                    used_pct: 45.0,
                    media_kind: DriveMediaKind::Nvme,
                    is_system_drive: true,
                }],
                uptime_hours: 4.5,
            },
            clean_targets,
            optional_features,
            startup_entries: vec![StartupEntry {
                id: "HKCU|Run|OneDrive".to_string(),
                name: "OneDrive".to_string(),
                command: "\"C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe\" /background"
                    .to_string(),
                source: StartupSource::RegistryHkcuRun,
                enabled: true,
                location: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_string(),
                hive: "HKCU".to_string(),
                reg_path: "Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_string(),
                approved_subkey: Some("Run".to_string()),
                is_wow64: false,
                policy_locked: false,
                is_microsoft: true,
            }],
            live_services: {
                let ls = vec![
                    LiveServiceInfo {
                        service_name: "DiagTrack".to_string(),
                        display_name: "Connected User Experiences and Telemetry".to_string(),
                        start_type: 2,
                        is_running: true,
                        binary_path: "C:\\Windows\\System32\\svchost.exe -k utcsvc -p".to_string(),
                        is_protected_core: false,
                        is_microsoft: true,
                    },
                    LiveServiceInfo {
                        service_name: "RpcSs".to_string(),
                        display_name: "Remote Procedure Call (RPC)".to_string(),
                        start_type: 2,
                        is_running: true,
                        binary_path: "C:\\Windows\\System32\\svchost.exe -k rpcss -p".to_string(),
                        is_protected_core: true,
                        is_microsoft: true,
                    },
                ];
                ls
            },
            onedrive_kfm_path: None,
            services: [("diagtrack".to_string(), 2u32), ("rpcss".to_string(), 2u32)]
                .into_iter()
                .collect(),
            tasks: HashMap::new(),
            appx_packages: HashSet::new(),
            hosts_content: "127.0.0.1 localhost\r\n".to_string(),
            cpu_info: CpuInfo {
                vendor: "GenuineIntel".to_string(),
                model_name: "Intel(R) Core(TM) i9-14900K (Sandbox)".to_string(),
                physical_cores: 8,
                logical_cores: 8,
                has_hybrid_topology: true,
                p_core_count: 4,
                e_core_count: 4,
            },
            gpus: vec![
                DetectedGpu {
                    name: "NVIDIA GeForce RTX 4090 (Sandbox)".to_string(),
                    pnp_instance_id:
                        "PCI\\VEN_10DE&DEV_2684&SUBSYS_000010DE&REV_A1\\4&1234567&0&0008"
                            .to_string(),
                    msi_enabled: true,
                    interrupt_priority: 2,
                    vendor: GpuVendor::Nvidia,
                    class_subkey: "0000".to_string(),
                    dedicated_vram_mb: 24576,
                },
                DetectedGpu {
                    name: "AMD Radeon RX 7900 XTX (Sandbox)".to_string(),
                    pnp_instance_id:
                        "PCI\\VEN_1002&DEV_744C&SUBSYS_00001002&REV_C8\\4&7654321&0&0008"
                            .to_string(),
                    msi_enabled: false,
                    interrupt_priority: 1,
                    vendor: GpuVendor::Amd,
                    class_subkey: "0001".to_string(),
                    dedicated_vram_mb: 24576,
                },
                DetectedGpu {
                    name: "Intel(R) UHD Graphics 770 (Sandbox)".to_string(),
                    pnp_instance_id:
                        "PCI\\VEN_8086&DEV_A780&SUBSYS_00008086&REV_04\\3&11583659&0&10".to_string(),
                    msi_enabled: false,
                    interrupt_priority: 1,
                    vendor: GpuVendor::Intel,
                    class_subkey: "0002".to_string(),
                    dedicated_vram_mb: 1024,
                },
            ],
            hags_enabled: true,
            mpo_disabled: false,
            core_parking: CoreParkingState {
                total_cores: 8,
                unparked_count: 4,
                parked_count: 4,
                min_cores_ac_pct: 50,
                min_cores_dc_pct: 10,
                max_cores_ac_pct: 100,
                is_fully_unparked: false,
                is_hybrid_architecture: true,
                cores,
                on_ac_power: true,
                max_cores_dc_pct: 100,
                pcore_min_ac_pct: Some(50),
                pcore_min_dc_pct: Some(10),
                pcore_max_ac_pct: Some(100),
                pcore_max_dc_pct: Some(100),
                thresholds_known: true,
            },
            restore_points: vec![RestorePoint {
                sequence_number: 1,
                description: "WinBlast0 Sandbox Checkpoint".to_string(),
                creation_time: "2026-11-10 08:00:00".to_string(),
            }],
            metrics_samples: VecDeque::new(),
            boot_records: Vec::new(),
            latency_snapshot: LatencySnapshot {
                timer_resolution_ns: 15_625_000,
                total_ram_mb: 32768,
                used_ram_mb: 11200,
                process_count: 142,
                thread_count: 2150,
                timestamp: Utc::now(),
            },
            latency_benchmark_before: LatencyBenchmarkSnapshot {
                stage: "BEFORE".to_string(),
                timestamp: "2026-11-10T08:00:00Z".to_string(),
                dpc: DpcJitterResult {
                    samples_count: 500,
                    avg_gap_us: 1012.4,
                    peak_jitter_us: 420,
                    timer_resolution_ms: 15.625,
                },
                targets: vec![TargetPingResult {
                    name: "Cloudflare (1.1.1.1)".to_string(),
                    rtt_min_ms: 11.2,
                    rtt_avg_ms: 14.5,
                    rtt_max_ms: 21.0,
                    jitter_ms: 1.8,
                    packet_loss_pct: 0.0,
                }],
                overall_avg_ping_ms: 14.5,
                overall_avg_jitter_ms: 1.8,
            },
            latency_benchmark_after: LatencyBenchmarkSnapshot {
                stage: "AFTER".to_string(),
                timestamp: "2026-11-10T08:05:00Z".to_string(),
                dpc: DpcJitterResult {
                    samples_count: 500,
                    avg_gap_us: 502.1,
                    peak_jitter_us: 110,
                    timer_resolution_ms: 0.500,
                },
                targets: vec![TargetPingResult {
                    name: "Cloudflare (1.1.1.1)".to_string(),
                    rtt_min_ms: 10.1,
                    rtt_avg_ms: 11.9,
                    rtt_max_ms: 15.0,
                    jitter_ms: 0.7,
                    packet_loss_pct: 0.0,
                }],
                overall_avg_ping_ms: 11.9,
                overall_avg_jitter_ms: 0.7,
            },
            inject_next_error: None,
            ops: Vec::new(),
            install: SandboxInstall::default(),
            ram: SandboxRam::default(),
        }
    }
}

/// Isolated, thread-safe sandbox environment implementing [`SystemBackend`].
#[derive(Debug, Clone)]
pub struct SandboxEnv {
    pub inner: Arc<RwLock<SandboxState>>,
    pub temp_dir: Arc<SandboxTempDir>,
}

impl Default for SandboxEnv {
    fn default() -> Self {
        Self::new()
    }
}

fn optional_feature_matches(candidate: &str, query: &str) -> bool {
    if candidate.eq_ignore_ascii_case(query) {
        return true;
    }
    let c_prefix = candidate
        .split_once("~~~~")
        .map(|(p, _)| p)
        .unwrap_or(candidate);
    let q_prefix = query.split_once("~~~~").map(|(p, _)| p).unwrap_or(query);
    !c_prefix.is_empty() && c_prefix.eq_ignore_ascii_case(q_prefix)
}

impl SandboxEnv {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(SandboxState::default())),
            temp_dir: Arc::new(SandboxTempDir::new()),
        }
    }

    #[inline]
    pub fn state_read(&self) -> std::sync::RwLockReadGuard<'_, SandboxState> {
        self.inner.read().unwrap_or_else(|e| e.into_inner())
    }

    #[inline]
    pub fn state_write(&self) -> std::sync::RwLockWriteGuard<'_, SandboxState> {
        self.inner.write().unwrap_or_else(|e| e.into_inner())
    }

    pub fn normalize_hive(hive: &str) -> String {
        match hive.trim().to_ascii_uppercase().as_str() {
            "HKLM" | "HKEY_LOCAL_MACHINE" => "HKLM".to_string(),
            "HKCU" | "HKEY_CURRENT_USER" => "HKCU".to_string(),
            "HKU" | "HKEY_USERS" => "HKU".to_string(),
            "HKCR" | "HKEY_CLASSES_ROOT" => "HKCR".to_string(),
            other => other.to_string(),
        }
    }

    pub fn normalize_reg_path(path: &str) -> String {
        path.trim().trim_matches(['\\', '/']).to_lowercase()
    }

    pub fn reg_key(hive: &str, path: &str, name: &str) -> (String, String, String) {
        (
            Self::normalize_hive(hive),
            Self::normalize_reg_path(path),
            normalize_reg_value_name(name).to_lowercase(),
        )
    }

    fn clear_reg_value_in_state(st: &mut SandboxState, key: &(String, String, String)) {
        st.registry.remove(key);
        st.reg_strings.remove(key);
        st.reg_binaries.remove(key);
        st.reg_raw.remove(key);
    }

    fn ensure_tree_path_in_state(st: &mut SandboxState, hive: &str, path: &str) {
        let norm_hive = Self::normalize_hive(hive);
        let norm_path = Self::normalize_reg_path(path);
        if norm_path.is_empty() {
            return;
        }
        let mut cur = String::new();
        for seg in norm_path.split('\\').filter(|s| !s.is_empty()) {
            if !cur.is_empty() {
                cur.push('\\');
            }
            cur.push_str(seg);
            st.reg_trees
                .entry((norm_hive.clone(), cur.clone()))
                .or_insert_with(|| RegTreeSnapshot {
                    subkey: String::new(),
                    values: Vec::new(),
                    children: Vec::new(),
                });
        }
    }

    fn write_dword_in_state(st: &mut SandboxState, hive: &str, path: &str, name: &str, value: u32) {
        let norm_name = normalize_reg_value_name(name);
        let key = Self::reg_key(hive, path, name);
        if st.ignored_writes.contains(&key) {
            return;
        }
        let (existing_numeric_sz, existing_expand_sz, existing_neg) = match st.reg_strings.get(&key)
        {
            Some(s) => {
                let t = s.value.trim();
                let is_u32 = t.parse::<u32>().is_ok();
                let neg_i32 = !is_u32 && t.parse::<i32>().is_ok_and(|n| n < 0);
                (is_u32 || t.parse::<i32>().is_ok(), s.expand_sz, neg_i32)
            }
            None => (false, false, false),
        };
        let known_sz = crate::core::reg_helpers::is_known_numeric_reg_sz(path, norm_name);
        Self::clear_reg_value_in_state(st, &key);
        Self::ensure_tree_path_in_state(st, hive, path);

        if existing_numeric_sz || known_sz {
            let str_val = if (existing_neg || known_sz) && (value as i32) < 0 {
                (value as i32).to_string()
            } else {
                value.to_string()
            };
            st.reg_strings.insert(
                key,
                RegStringValue {
                    value: str_val,
                    expand_sz: existing_expand_sz,
                },
            );
        } else {
            st.registry.insert(key, value);
        }
    }

    fn write_raw_in_state(
        st: &mut SandboxState,
        hive: &str,
        path: &str,
        name: &str,
        raw: &RegRawSnapshot,
    ) -> Result<()> {
        let bytes = crate::core::reg_helpers::decode_hex(&raw.hex_bytes)?;
        let key = Self::reg_key(hive, path, name);
        Self::clear_reg_value_in_state(st, &key);
        Self::ensure_tree_path_in_state(st, hive, path);
        match raw.reg_type {
            4 if bytes.len() == 4 => {
                let dw = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                st.registry.insert(key, dw);
            }
            3 => {
                st.reg_binaries.insert(key, bytes);
            }
            1 | 2 if bytes.len() % 2 == 0 => {
                let mut units: Vec<u16> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&c| u16::from_le_bytes(c))
                    .collect();
                while units.last() == Some(&0) {
                    units.pop();
                }
                st.reg_strings.insert(
                    key,
                    RegStringValue {
                        value: String::from_utf16_lossy(&units),
                        expand_sz: raw.reg_type == 2,
                    },
                );
            }
            _ => {
                st.reg_raw.insert(key, raw.clone());
            }
        }
        Ok(())
    }

    fn restore_tree_into_state(
        st: &mut SandboxState,
        hive: &str,
        path: &str,
        snapshot: &RegTreeSnapshot,
    ) -> Result<()> {
        let norm_hive = Self::normalize_hive(hive);
        let norm_path = Self::normalize_reg_path(path);
        Self::ensure_tree_path_in_state(st, &norm_hive, &norm_path);
        st.reg_trees
            .insert((norm_hive.clone(), norm_path.clone()), snapshot.clone());
        for (vname, raw) in &snapshot.values {
            Self::write_raw_in_state(st, &norm_hive, &norm_path, vname, raw)?;
        }
        for child in &snapshot.children {
            let child_path = format!("{}\\{}", norm_path, child.subkey);
            Self::restore_tree_into_state(st, &norm_hive, &child_path, child)?;
        }
        Ok(())
    }

    fn remove_appx_family_in_state(
        st: &mut SandboxState,
        clean_lower: &str,
        raw_family: &str,
    ) -> usize {
        let clean_norm =
            features_apps::normalize_appx_family_name(clean_lower).to_ascii_lowercase();
        let (name_part, pub_part) =
            crate::scanner::appx_scanner::split_appx_name_and_publisher(&clean_norm);
        let before = st.appx_packages.len();
        st.appx_packages.retain(|pkg| {
            let pkg_lower = pkg.to_ascii_lowercase();
            !crate::scanner::appx_scanner::appx_package_matches_family(
                &pkg_lower,
                &clean_norm,
                name_part,
                pub_part,
            )
        });
        let removed = before.saturating_sub(st.appx_packages.len());
        st.ops.push(SandboxOp::AppxRemove {
            family: raw_family.to_string(),
        });
        removed
    }

    fn resolve_net_interface_paths_in_state(
        st: &SandboxState,
        hive: &str,
        path: &str,
    ) -> (bool, Vec<String>) {
        const IFACES_PREFIX_LOWER: &str =
            "system\\currentcontrolset\\services\\tcpip\\parameters\\interfaces\\";
        const FALLBACK_GUID: &str = "{00000000-0000-0000-0000-000000000000}";

        let is_hklm = hive.trim().eq_ignore_ascii_case("HKLM")
            || hive.trim().eq_ignore_ascii_case("HKEY_LOCAL_MACHINE");
        let lower = path.trim().to_ascii_lowercase();
        if !is_hklm || !lower.contains("<net_interface_guid>") {
            return (false, vec![path.to_string()]);
        }

        let mut guids: Vec<String> = Vec::new();
        for (h, p, _) in st
            .registry
            .keys()
            .chain(st.reg_strings.keys())
            .chain(st.reg_binaries.keys())
            .chain(st.reg_raw.keys())
        {
            if h == "HKLM" && p.starts_with(IFACES_PREFIX_LOWER) {
                let rest = &p[IFACES_PREFIX_LOWER.len()..];
                let seg = rest.split('\\').next().unwrap_or("");
                if !seg.is_empty()
                    && seg != "<net_interface_guid>"
                    && !guids.iter().any(|g| g.eq_ignore_ascii_case(seg))
                {
                    guids.push(seg.to_string());
                }
            }
        }
        guids.sort();
        if guids.is_empty() {
            guids.push(FALLBACK_GUID.to_string());
        }
        let resolved = guids
            .into_iter()
            .map(|g| {
                crate::scanner::registry_scanner::replace_placeholder_ci(
                    path,
                    "<NET_INTERFACE_GUID>",
                    &g,
                )
            })
            .collect();
        (true, resolved)
    }

    fn resolve_target_paths_in_state(
        st: &SandboxState,
        hive: &str,
        path: &str,
        gpu_vendor: Option<&str>,
    ) -> Result<Vec<String>> {
        let (is_net, net_paths) = Self::resolve_net_interface_paths_in_state(st, hive, path);
        if is_net {
            return Ok(net_paths);
        }
        use crate::scanner::registry_scanner::{monitor_paths, MONITOR_PLACEHOLDER};
        if path.contains(MONITOR_PLACEHOLDER) {
            return Ok(monitor_paths(path, &st.monitor_stores, &st.connected_monitors));
        }

        const DISPLAY_CLASS_LOWER: &str =
            "system\\currentcontrolset\\control\\class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
        if !hive.eq_ignore_ascii_case("HKLM") && !hive.eq_ignore_ascii_case("HKEY_LOCAL_MACHINE") {
            return Ok(vec![path.to_string()]);
        }
        let lower = path.to_ascii_lowercase();
        if !lower.starts_with(DISPLAY_CLASS_LOWER) {
            return Ok(vec![path.to_string()]);
        }
        let rest = path[DISPLAY_CLASS_LOWER.len()..].trim_start_matches('\\');
        let (sub_seg, suffix) = match rest.find('\\') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, ""),
        };
        let wanted = gpu::parse_target_vendor(gpu_vendor);
        if wanted.is_none() && !sub_seg.is_empty() && !sub_seg.eq_ignore_ascii_case("0000") {
            return Ok(vec![path.to_string()]);
        }
        let mut out = Vec::new();
        for g in &st.gpus {
            if g.class_subkey.is_empty() {
                continue;
            }
            let is_match = match wanted {
                Some(w) => g.vendor == w,
                None => g.vendor == GpuVendor::Nvidia || g.vendor == GpuVendor::Amd,
            };
            if is_match {
                out.push(format!(
                    "{}\\{}{}",
                    gpu::DISPLAY_CLASS_PREFIX,
                    g.class_subkey,
                    suffix
                ));
            }
        }
        if out.is_empty() {
            if let Some(w) = wanted {
                return Err(WinBlastError::Hardware(format!(
                    "No {} GPU adapter detected in sandbox",
                    w.as_str()
                )));
            }
            Ok(vec![path.to_string()])
        } else {
            Ok(out)
        }
    }

    /// Every registry value in the sandbox as `hive\\path\\name -> type:hex`, read through
    /// `reg_get_raw`, so tests can compare exact bytes and types, not just scan states (G2).
    pub fn registry_snapshot(&self) -> std::collections::BTreeMap<String, String> {
        let keys: Vec<(String, String, String)> = {
            let st = self.state_read();
            st.registry
                .keys()
                .chain(st.reg_strings.keys())
                .chain(st.reg_binaries.keys())
                .chain(st.reg_raw.keys())
                .cloned()
                .collect()
        };
        keys.into_iter()
            .filter_map(|(h, p, n)| {
                let raw = self.reg_get_raw(&h, &p, &n)?;
                Some((format!("{h}\\{p}\\{n}").to_ascii_lowercase(), format!("{}:{}", raw.reg_type, raw.hex_bytes)))
            })
            .collect()
    }

    /// Seed initial "stock unoptimized" Windows values matching all given tweak actions.
    pub fn seed_tweak_defaults(&self, actions: &[TweakAction]) {
        self.seed_actions_with_vendor(actions, None);
    }

    fn seed_actions_with_vendor(&self, actions: &[TweakAction], gpu_vendor: Option<&str>) {
        let mut st = self.state_write();
        let active_scheme = st.active_power_scheme.clone();
        for action in actions {
            match action {
                TweakAction::RegistryDword {
                    hive,
                    path,
                    name,
                    default_value,
                    absent_is_default,
                    ..
                } => {
                    let paths = Self::resolve_target_paths_in_state(&st, hive, path, gpu_vendor)
                        .unwrap_or_else(|_| vec![path.to_string()]);
                    for rp in paths {
                        if *absent_is_default {
                            let k = Self::reg_key(hive, &rp, name);
                            Self::clear_reg_value_in_state(&mut st, &k);
                            Self::ensure_tree_path_in_state(&mut st, hive, &rp);
                        } else {
                            Self::write_dword_in_state(&mut st, hive, &rp, name, *default_value);
                        }
                    }
                }
                TweakAction::RegistryString {
                    hive,
                    path,
                    name,
                    default_value,
                    expand_sz,
                    absent_is_default,
                    ..
                } => {
                    let paths = Self::resolve_target_paths_in_state(&st, hive, path, gpu_vendor)
                        .unwrap_or_else(|_| vec![path.to_string()]);
                    for rp in paths {
                        let k = Self::reg_key(hive, &rp, name);
                        Self::clear_reg_value_in_state(&mut st, &k);
                        if !(*absent_is_default || default_value == "__ABSENT__") {
                            Self::ensure_tree_path_in_state(&mut st, hive, &rp);
                            st.reg_strings.insert(
                                k,
                                RegStringValue {
                                    value: default_value.clone(),
                                    expand_sz: *expand_sz,
                                },
                            );
                        }
                    }
                }
                TweakAction::RegistryDelete { hive, path, name } => {
                    let k = Self::reg_key(hive, path, name);
                    Self::clear_reg_value_in_state(&mut st, &k);
                    Self::ensure_tree_path_in_state(&mut st, hive, path);
                    st.reg_raw.insert(
                        k,
                        RegRawSnapshot {
                            reg_type: 4,
                            hex_bytes: "01000000".to_string(),
                        },
                    );
                }
                TweakAction::RegistryDeleteTree { hive, path } => {
                    let k = (Self::normalize_hive(hive), Self::normalize_reg_path(path));
                    Self::ensure_tree_path_in_state(&mut st, hive, path);
                    st.reg_trees.insert(
                        k,
                        RegTreeSnapshot {
                            subkey: String::new(),
                            values: vec![(
                                "".to_string(),
                                RegRawSnapshot {
                                    reg_type: 1,
                                    hex_bytes: "74006500730074000000".to_string(),
                                },
                            )],
                            children: Vec::new(),
                        },
                    );
                }
                TweakAction::RegistryBinaryBit {
                    hive,
                    path,
                    name,
                    byte_index,
                    min_length,
                    bit_mask,
                    default_bits,
                    default_full_hex,
                    ..
                } => {
                    let k = Self::reg_key(hive, path, name);
                    let mut buf = st
                        .reg_binaries
                        .get(&k)
                        .cloned()
                        .or_else(|| {
                            default_full_hex
                                .as_deref()
                                .and_then(|h| crate::core::reg_helpers::decode_hex(h).ok())
                        })
                        .unwrap_or_else(|| vec![0x9E, 0x3E, 0x07, 0x80, 0x12, 0x00, 0x00, 0x00]);
                    let req_len = (*min_length).max(byte_index + 1);
                    if buf.len() < req_len {
                        buf.resize(req_len, 0);
                    }
                    buf[*byte_index] = (buf[*byte_index] & !bit_mask) | (default_bits & bit_mask);
                    Self::clear_reg_value_in_state(&mut st, &k);
                    Self::ensure_tree_path_in_state(&mut st, hive, path);
                    st.reg_binaries.insert(k, buf);
                }
                TweakAction::CompositeStringKey {
                    hive,
                    path,
                    name,
                    entry_key,
                    default_entry_value,
                    pair_separator,
                    kv_separator,
                    trailing_separator,
                    ..
                } => {
                    let k = Self::reg_key(hive, path, name);
                    if default_entry_value != "__ABSENT__" {
                        let existing = st.reg_strings.get(&k).map(|s| s.value.clone());
                        let (merged, _) = crate::core::reg_helpers::merge_composite_pair(
                            existing.as_deref(),
                            entry_key,
                            default_entry_value,
                            pair_separator,
                            kv_separator,
                            *trailing_separator,
                        );
                        if !merged.is_empty() {
                            Self::clear_reg_value_in_state(&mut st, &k);
                            Self::ensure_tree_path_in_state(&mut st, hive, path);
                            st.reg_strings.insert(
                                k,
                                RegStringValue {
                                    value: merged,
                                    expand_sz: false,
                                },
                            );
                        }
                    }
                }
                TweakAction::RegistryDynamicDword {
                    hive,
                    path,
                    name,
                    default_value,
                    ..
                } => {
                    Self::write_dword_in_state(&mut st, hive, path, name, *default_value);
                }
                TweakAction::PowerCfgSetting {
                    subgroup_guid,
                    setting_guid,
                    scheme_guid,
                    default_ac,
                    default_dc,
                    ..
                } => {
                    let scheme = scheme_guid
                        .as_deref()
                        .map(power::normalize_guid_str)
                        .unwrap_or_else(|| active_scheme.clone());
                    st.power_settings.insert(
                        (
                            scheme,
                            power::normalize_guid_str(subgroup_guid),
                            power::normalize_guid_str(setting_guid),
                        ),
                        (*default_ac, *default_dc),
                    );
                }
                TweakAction::ServiceState {
                    service_name,
                    default_start_type,
                    ..
                } => {
                    let svc_key = service_name.trim().to_lowercase();
                    st.services.insert(svc_key, *default_start_type);
                    if let Some(ls) = st
                        .live_services
                        .iter_mut()
                        .find(|s| s.service_name.eq_ignore_ascii_case(service_name.trim()))
                    {
                        ls.start_type = *default_start_type;
                        if *default_start_type == 4 {
                            ls.is_running = false;
                        }
                    }
                }
                TweakAction::ScheduledTask { task_path, enable } => {
                    st.tasks.insert(normalize_task_path(task_path), !*enable);
                }
                TweakAction::AppXPackage { package_family } => {
                    let clean = features_apps::normalize_appx_family_name(package_family.trim())
                        .to_ascii_lowercase();
                    let (name, pub_opt) =
                        crate::scanner::appx_scanner::split_appx_name_and_publisher(&clean);
                    if let Some(pub_id) = pub_opt {
                        st.appx_packages
                            .insert(format!("{}_2.1.0.0_x64__{}", name, pub_id));
                    } else {
                        st.appx_packages.insert(clean);
                    }
                }
                TweakAction::WindowsFeature {
                    feature_name,
                    kind,
                    enable,
                } => {
                    let target_state = if *enable {
                        FeatureInstallState::Disabled
                    } else {
                        FeatureInstallState::Enabled
                    };
                    if let Some(f) = st
                        .optional_features
                        .iter_mut()
                        .find(|f| optional_feature_matches(&f.name, feature_name))
                    {
                        f.state = target_state;
                    } else {
                        st.optional_features.push(WindowsOptionalFeature {
                            name: feature_name.clone(),
                            display_name: feature_name.clone(),
                            description: "Sandbox feature".to_string(),
                            kind: *kind,
                            state: target_state,
                            is_curated_bloat: false,
                        });
                    }
                }
            }
        }
    }

    /// Seed defaults specifically resolving multi-GPU paths via optional `gpu_vendor`.
    pub fn seed_tweak_defaults_for_tweak(&self, tweak: &TweakDefinition) {
        self.seed_actions_with_vendor(&tweak.actions, tweak.gpu_vendor.as_deref());
    }

    /// Seed defaults for every tweak in a slice (ideal for populated UI preview/testing).
    pub fn seed_all_tweaks(&self, tweaks: &[TweakDefinition]) {
        for tweak in tweaks {
            self.seed_tweak_defaults_for_tweak(tweak);
        }
    }

    fn take_injected_error(&self) -> Result<()> {
        let mut st = self.state_write();
        if let Some(msg) = st.inject_next_error.take() {
            return Err(WinBlastError::TweakFailed(msg));
        }
        Ok(())
    }

    fn sync_parking_in_state(st: &mut SandboxState, snap: &parking::ParkingSnapshot) {
        let scheme = st.active_power_scheme.clone();
        let sub = parking::SUB_PROCESSOR.to_string();
        st.power_settings.insert(
            (scheme.clone(), sub.clone(), parking::CPMINCORES.to_string()),
            (snap.min_ac, snap.min_dc),
        );
        st.power_settings.insert(
            (scheme.clone(), sub.clone(), parking::CPMAXCORES.to_string()),
            (snap.max_ac, snap.max_dc),
        );
        if st.core_parking.is_hybrid_architecture {
            if let Some(v) = snap.min1 {
                st.power_settings.insert(
                    (
                        scheme.clone(),
                        sub.clone(),
                        parking::CPMINCORES1.to_string(),
                    ),
                    v,
                );
            }
            if let Some(v) = snap.max1 {
                st.power_settings
                    .insert((scheme, sub, parking::CPMAXCORES1.to_string()), v);
            }
        }

        st.core_parking.on_ac_power = true;
        st.core_parking.min_cores_ac_pct = snap.min_ac;
        st.core_parking.min_cores_dc_pct = snap.min_dc;
        st.core_parking.max_cores_ac_pct = snap.max_ac;
        st.core_parking.max_cores_dc_pct = snap.max_dc;
        st.core_parking.pcore_min_ac_pct = snap.min1.map(|(ac, _)| ac);
        st.core_parking.pcore_min_dc_pct = snap.min1.map(|(_, dc)| dc);
        st.core_parking.pcore_max_ac_pct = snap.max1.map(|(ac, _)| ac);
        st.core_parking.pcore_max_dc_pct = snap.max1.map(|(_, dc)| dc);

        let is_unparked = parking::compute_is_fully_unparked(
            true,
            st.core_parking.is_hybrid_architecture,
            snap.min_ac,
            snap.min_dc,
            snap.max_ac,
            snap.max_dc,
            snap.min1,
            snap.max1,
        );
        st.core_parking.is_fully_unparked = is_unparked;

        let total = st.core_parking.total_cores;
        let active = if is_unparked {
            total
        } else {
            let eff_pct = snap.min_ac.min(snap.max_ac);
            ((total as f64 * (eff_pct as f64 / 100.0)).ceil() as usize).clamp(1, total)
        };
        st.core_parking.unparked_count = active;
        st.core_parking.parked_count = total.saturating_sub(active);
        for (i, c) in st.core_parking.cores.iter_mut().enumerate() {
            c.is_parked = i >= active;
        }
    }
}

struct SandboxMetricsSampler {
    inner: Arc<RwLock<SandboxState>>,
    tick: f32,
}

impl MetricsSampler for SandboxMetricsSampler {
    fn sample(&mut self) -> SystemMetrics {
        let mut st = self.inner.write().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = st.metrics_samples.pop_front() {
            return m;
        }
        self.tick += 1.0;
        let cpu = 18.0 + (self.tick * 0.7).sin().abs() * 25.0;
        SystemMetrics {
            cpu_usage: cpu,
            core_usages: st.core_parking.cores.iter().map(|c| c.usage_pct).collect(),
            core_parked: st.core_parking.cores.iter().map(|c| c.is_parked).collect(),
            total_ram_mb: 32768,
            used_ram_mb: 11200,
            available_ram_mb: 21568,
            ram_percentage: 34.2,
            process_count: 142,
            thread_count: 2150,
            timer_resolution_ns: 15_625_000,
            timestamp: Utc::now(),
        }
    }
}

impl SystemBackend for SandboxEnv {
    fn is_elevated(&self) -> bool {
        self.state_read().elevated
    }

    fn detect_os(&self) -> Result<WindowsInfo> {
        Ok(self.state_read().os_info.clone())
    }

    fn default_ledger_path(&self) -> PathBuf {
        self.temp_dir.path.join("winblast0_sandbox_ledger.db")
    }

    fn default_profile_path(&self) -> PathBuf {
        self.temp_dir.path.join("winblast0_sandbox_profile.wb0")
    }

    fn reg_get_dword(&self, hive: &str, path: &str, name: &str) -> Option<u32> {
        self.reg_get_dword_for_vendor(hive, path, name, None)
    }

    fn reg_set_dword(&self, hive: &str, path: &str, name: &str, value: u32) -> Result<()> {
        self.reg_set_dword_for_vendor(hive, path, name, value, None)
    }

    fn reg_delete_value(&self, hive: &str, path: &str, name: &str) -> Result<()> {
        self.reg_delete_value_for_vendor(hive, path, name, None)
    }

    fn reg_get_dword_for_vendor(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        gpu_vendor: Option<&str>,
    ) -> Option<u32> {
        let st = self.state_read();
        let resolved = Self::resolve_target_paths_in_state(&st, hive, path, gpu_vendor).ok()?;
        if resolved.is_empty() {
            return None;
        }
        let mut consensus: Option<u32> = None;
        for rp in resolved {
            let key = Self::reg_key(hive, &rp, name);
            let val = if let Some(&dw) = st.registry.get(&key) {
                dw
            } else if let Some(s) = st.reg_strings.get(&key) {
                let t = s.value.trim();
                if let Ok(u) = t.parse::<u32>() {
                    u
                } else {
                    t.parse::<i32>().ok()? as u32
                }
            } else {
                let raw = st.reg_raw.get(&key)?;
                let bytes = crate::core::reg_helpers::decode_hex(&raw.hex_bytes).ok()?;
                match raw.reg_type {
                    4 if bytes.len() >= 4 => {
                        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
                    }
                    5 if bytes.len() >= 4 => {
                        u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
                    }
                    11 if bytes.len() >= 8 => {
                        let q = u64::from_le_bytes([
                            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6],
                            bytes[7],
                        ]);
                        u32::try_from(q).ok()?
                    }
                    _ => return None,
                }
            };
            match consensus {
                None => consensus = Some(val),
                Some(prev) if prev == val => {}
                Some(_) => return None,
            }
        }
        consensus
    }

    fn reg_set_dword_for_vendor(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        value: u32,
        gpu_vendor: Option<&str>,
    ) -> Result<()> {
        self.take_injected_error()?;
        validate_registry_mutation_path(hive, path, false)?;
        let norm_hive = Self::normalize_hive(hive);
        let mut st = self.state_write();
        let resolved = Self::resolve_target_paths_in_state(&st, hive, path, gpu_vendor)?;
        for rp in resolved {
            Self::write_dword_in_state(&mut st, &norm_hive, &rp, name, value);
            st.ops.push(SandboxOp::RegSet {
                hive: norm_hive.clone(),
                path: rp,
                name: name.to_string(),
                value,
            });
        }
        Ok(())
    }

    fn reg_delete_value_for_vendor(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        gpu_vendor: Option<&str>,
    ) -> Result<()> {
        self.take_injected_error()?;
        validate_registry_mutation_path(hive, path, false)?;
        let norm_hive = Self::normalize_hive(hive);
        let mut st = self.state_write();
        let resolved = Self::resolve_target_paths_in_state(&st, hive, path, gpu_vendor)?;
        for rp in resolved {
            let key = Self::reg_key(&norm_hive, &rp, name);
            Self::clear_reg_value_in_state(&mut st, &key);
            st.ops.push(SandboxOp::RegDelete {
                hive: norm_hive.clone(),
                path: rp,
                name: name.to_string(),
            });
        }
        Ok(())
    }

    fn reg_get_string(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        gpu_vendor: Option<&str>,
    ) -> Option<RegStringValue> {
        let st = self.state_read();
        let resolved = Self::resolve_target_paths_in_state(&st, hive, path, gpu_vendor).ok()?;
        for rp in resolved {
            let key = Self::reg_key(hive, &rp, name);
            if let Some(v) = st.reg_strings.get(&key) {
                return Some(v.clone());
            }
        }
        None
    }

    fn reg_set_string(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        value: &str,
        expand_sz: bool,
        gpu_vendor: Option<&str>,
    ) -> Result<()> {
        self.take_injected_error()?;
        validate_registry_mutation_path(hive, path, false)?;
        let norm_hive = Self::normalize_hive(hive);
        let mut st = self.state_write();
        let resolved = Self::resolve_target_paths_in_state(&st, hive, path, gpu_vendor)?;
        for rp in resolved {
            let key = Self::reg_key(&norm_hive, &rp, name);
            Self::clear_reg_value_in_state(&mut st, &key);
            Self::ensure_tree_path_in_state(&mut st, &norm_hive, &rp);
            st.reg_strings.insert(
                key,
                RegStringValue {
                    value: value.to_string(),
                    expand_sz,
                },
            );
            st.ops.push(SandboxOp::RegSetString {
                hive: norm_hive.clone(),
                path: rp,
                name: name.to_string(),
                value: value.to_string(),
                expand_sz,
            });
        }
        Ok(())
    }

    fn reg_get_binary(&self, hive: &str, path: &str, name: &str) -> Option<Vec<u8>> {
        let key = Self::reg_key(hive, path, name);
        self.state_read().reg_binaries.get(&key).cloned()
    }

    fn reg_set_binary(&self, hive: &str, path: &str, name: &str, bytes: &[u8]) -> Result<()> {
        self.take_injected_error()?;
        validate_registry_mutation_path(hive, path, false)?;
        let norm_hive = Self::normalize_hive(hive);
        let key = Self::reg_key(&norm_hive, path, name);
        let mut st = self.state_write();
        Self::clear_reg_value_in_state(&mut st, &key);
        Self::ensure_tree_path_in_state(&mut st, &norm_hive, path);
        st.reg_binaries.insert(key, bytes.to_vec());
        st.ops.push(SandboxOp::RegSetBinary {
            hive: norm_hive,
            path: path.to_string(),
            name: name.to_string(),
            len: bytes.len(),
        });
        Ok(())
    }

    fn reg_get_raw(&self, hive: &str, path: &str, name: &str) -> Option<RegRawSnapshot> {
        let key = Self::reg_key(hive, path, name);
        let st = self.state_read();
        if let Some(raw) = st.reg_raw.get(&key) {
            return Some(raw.clone());
        }
        if let Some(dw) = st.registry.get(&key) {
            return Some(RegRawSnapshot {
                reg_type: 4,
                hex_bytes: crate::core::reg_helpers::encode_hex(&dw.to_le_bytes()),
            });
        }
        if let Some(bin) = st.reg_binaries.get(&key) {
            return Some(RegRawSnapshot {
                reg_type: 3,
                hex_bytes: crate::core::reg_helpers::encode_hex(bin),
            });
        }
        if let Some(s) = st.reg_strings.get(&key) {
            let mut bytes = Vec::with_capacity((s.value.len() + 1) * 2);
            for unit in s.value.encode_utf16() {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            bytes.extend_from_slice(&[0u8, 0u8]);
            return Some(RegRawSnapshot {
                reg_type: if s.expand_sz { 2 } else { 1 },
                hex_bytes: crate::core::reg_helpers::encode_hex(&bytes),
            });
        }
        None
    }

    fn reg_set_raw(&self, hive: &str, path: &str, name: &str, raw: &RegRawSnapshot) -> Result<()> {
        self.take_injected_error()?;
        validate_registry_mutation_path(hive, path, false)?;
        let mut st = self.state_write();
        Self::write_raw_in_state(&mut st, hive, path, name, raw)
    }

    fn reg_resolve_paths(
        &self,
        hive: &str,
        path: &str,
        gpu_vendor: Option<&str>,
        delete_mode: bool,
    ) -> Result<Vec<String>> {
        let _ = delete_mode;
        let st = self.state_read();
        Self::resolve_target_paths_in_state(&st, hive, path, gpu_vendor)
    }

    fn reg_set_dword_literal(&self, hive: &str, path: &str, name: &str, value: u32) -> Result<()> {
        self.take_injected_error()?;
        validate_registry_mutation_path(hive, path, false)?;
        let norm_hive = Self::normalize_hive(hive);
        let mut st = self.state_write();
        Self::write_dword_in_state(&mut st, &norm_hive, path, name, value);
        st.ops.push(SandboxOp::RegSet {
            hive: norm_hive,
            path: path.to_string(),
            name: name.to_string(),
            value,
        });
        Ok(())
    }

    fn reg_set_string_literal(
        &self,
        hive: &str,
        path: &str,
        name: &str,
        value: &str,
        expand_sz: bool,
    ) -> Result<()> {
        self.take_injected_error()?;
        validate_registry_mutation_path(hive, path, false)?;
        let norm_hive = Self::normalize_hive(hive);
        let mut st = self.state_write();
        let key = Self::reg_key(&norm_hive, path, name);
        Self::clear_reg_value_in_state(&mut st, &key);
        Self::ensure_tree_path_in_state(&mut st, &norm_hive, path);
        st.reg_strings.insert(
            key,
            RegStringValue {
                value: value.to_string(),
                expand_sz,
            },
        );
        st.ops.push(SandboxOp::RegSetString {
            hive: norm_hive,
            path: path.to_string(),
            name: name.to_string(),
            value: value.to_string(),
            expand_sz,
        });
        Ok(())
    }

    fn reg_delete_value_literal(&self, hive: &str, path: &str, name: &str) -> Result<()> {
        self.take_injected_error()?;
        validate_registry_mutation_path(hive, path, false)?;
        let norm_hive = Self::normalize_hive(hive);
        let mut st = self.state_write();
        let key = Self::reg_key(&norm_hive, path, name);
        Self::clear_reg_value_in_state(&mut st, &key);
        st.ops.push(SandboxOp::RegDelete {
            hive: norm_hive,
            path: path.to_string(),
            name: name.to_string(),
        });
        Ok(())
    }

    fn reg_delete_key_if_empty(&self, hive: &str, path: &str) -> Result<()> {
        let norm_hive = Self::normalize_hive(hive);
        let norm_path = Self::normalize_reg_path(path);
        let prefix = format!("{}\\", norm_path);
        let mut st = self.state_write();
        let has_values = st
            .registry
            .keys()
            .chain(st.reg_strings.keys())
            .chain(st.reg_binaries.keys())
            .chain(st.reg_raw.keys())
            .any(|(h, p, _)| h == &norm_hive && (p == &norm_path || p.starts_with(&prefix)));
        let has_children = st
            .reg_trees
            .keys()
            .any(|(h, p)| h == &norm_hive && p.starts_with(&prefix));
        if !has_values && !has_children {
            st.reg_trees.remove(&(norm_hive, norm_path));
        }
        Ok(())
    }

    fn reg_key_exists(&self, hive: &str, path: &str) -> bool {
        let norm_hive = Self::normalize_hive(hive);
        let norm_path = Self::normalize_reg_path(path);
        let prefix = format!("{}\\", norm_path);
        let st = self.state_read();
        if st
            .reg_trees
            .contains_key(&(norm_hive.clone(), norm_path.clone()))
        {
            return true;
        }
        st.registry
            .keys()
            .chain(st.reg_strings.keys())
            .chain(st.reg_binaries.keys())
            .chain(st.reg_raw.keys())
            .any(|(h, p, _)| h == &norm_hive && (p == &norm_path || p.starts_with(&prefix)))
    }

    fn reg_snapshot_tree(&self, hive: &str, path: &str) -> Result<Option<RegTreeSnapshot>> {
        let k = (Self::normalize_hive(hive), Self::normalize_reg_path(path));
        Ok(self.state_read().reg_trees.get(&k).cloned())
    }

    fn reg_delete_tree(&self, hive: &str, path: &str) -> Result<()> {
        self.take_injected_error()?;
        validate_registry_mutation_path(hive, path, true)?;
        let norm_hive = Self::normalize_hive(hive);
        let norm_path = Self::normalize_reg_path(path);
        let prefix = format!("{}\\", norm_path);
        let mut st = self.state_write();
        st.reg_trees
            .retain(|(h, p), _| !(h == &norm_hive && (p == &norm_path || p.starts_with(&prefix))));
        st.registry.retain(|(h, p, _), _| {
            !(h == &norm_hive && (p == &norm_path || p.starts_with(&prefix)))
        });
        st.reg_strings.retain(|(h, p, _), _| {
            !(h == &norm_hive && (p == &norm_path || p.starts_with(&prefix)))
        });
        st.reg_binaries.retain(|(h, p, _), _| {
            !(h == &norm_hive && (p == &norm_path || p.starts_with(&prefix)))
        });
        st.reg_raw.retain(|(h, p, _), _| {
            !(h == &norm_hive && (p == &norm_path || p.starts_with(&prefix)))
        });
        st.ops.push(SandboxOp::RegDeleteTree {
            hive: norm_hive,
            path: path.to_string(),
        });
        Ok(())
    }

    fn reg_restore_tree(&self, hive: &str, path: &str, snapshot: &RegTreeSnapshot) -> Result<()> {
        self.take_injected_error()?;
        validate_registry_mutation_path(hive, path, true)?;
        let mut st = self.state_write();
        Self::restore_tree_into_state(&mut st, hive, path, snapshot)
    }

    fn total_physical_ram_kb(&self) -> u64 {
        self.state_read().total_ram_kb
    }

    fn logical_core_count(&self) -> u32 {
        self.state_read().logical_cores
    }

    fn detect_platform_security(&self) -> PlatformSecurityInfo {
        self.state_read().platform_security.clone()
    }

    fn get_active_power_scheme(&self) -> Result<String> {
        Ok(self.state_read().active_power_scheme.clone())
    }

    fn list_power_schemes(&self) -> Vec<PowerSchemeInfo> {
        self.state_read().power_schemes.clone()
    }

    fn set_active_power_scheme(&self, scheme_guid: &str) -> Result<()> {
        self.take_injected_error()?;
        let _ = power::parse_guid(scheme_guid)?;
        let norm = power::normalize_guid_str(scheme_guid);
        let mut st = self.state_write();
        if !st
            .power_schemes
            .iter()
            .any(|p| p.guid.eq_ignore_ascii_case(&norm))
        {
            return Err(WinBlastError::Hardware(format!(
                "Power scheme {} does not exist in sandbox",
                norm
            )));
        }
        st.active_power_scheme = norm.clone();
        for p in &mut st.power_schemes {
            p.is_active = p.guid.eq_ignore_ascii_case(&norm);
        }
        Ok(())
    }

    fn create_and_activate_performance_plan(&self) -> Result<String> {
        self.take_injected_error()?;
        let guid = "e9a42b02-d5df-448d-aa00-03f14749eb61".to_string();
        let mut st = self.state_write();
        if !st.power_schemes.iter().any(|p| p.guid == guid) {
            st.power_schemes.push(PowerSchemeInfo {
                guid: guid.clone(),
                friendly_name: "WinBlast0 Ultimate Performance".to_string(),
                is_active: true,
            });
        }
        st.active_power_scheme = guid.clone();
        for p in &mut st.power_schemes {
            p.is_active = p.guid == guid;
        }
        Ok(guid)
    }

    fn read_power_setting_index(
        &self,
        scheme_guid: Option<&str>,
        subgroup_guid: &str,
        setting_guid: &str,
    ) -> Result<(u32, u32)> {
        if let Some(sg) = scheme_guid {
            let _ = power::parse_guid(sg)?;
        }
        let _ = power::parse_guid(subgroup_guid)?;
        let _ = power::parse_guid(setting_guid)?;
        let st = self.state_read();
        let scheme = scheme_guid
            .map(power::normalize_guid_str)
            .unwrap_or_else(|| st.active_power_scheme.clone());
        let key = (
            scheme,
            power::normalize_guid_str(subgroup_guid),
            power::normalize_guid_str(setting_guid),
        );
        st.power_settings.get(&key).copied().ok_or_else(|| {
            WinBlastError::Hardware(format!(
                "Sandbox power setting absent: {} / {}",
                subgroup_guid, setting_guid
            ))
        })
    }

    fn read_power_setting_exact(
        &self,
        scheme_guid: Option<&str>,
        subgroup_guid: &str,
        setting_guid: &str,
    ) -> Result<(Option<u32>, Option<u32>)> {
        let (ac, dc) = self.read_power_setting_index(scheme_guid, subgroup_guid, setting_guid)?;
        let st = self.state_read();
        let (no_ac, no_dc) = st
            .power_unreadable
            .get(&power::normalize_guid_str(setting_guid))
            .copied()
            .unwrap_or((false, false));
        Ok(((!no_ac).then_some(ac), (!no_dc).then_some(dc)))
    }

    fn power_setting_info(&self, _subgroup_guid: &str, setting_guid: &str) -> power::PowerSettingInfo {
        self.state_read()
            .power_infos
            .get(&power::normalize_guid_str(setting_guid))
            .cloned()
            .unwrap_or(power::PowerSettingInfo {
                range: Some((0, u32::MAX)),
                step: 1,
                ..Default::default()
            })
    }

    fn power_setting_default(
        &self,
        _scheme_guid: &str,
        _subgroup_guid: &str,
        setting_guid: &str,
    ) -> Option<(u32, u32)> {
        self.state_read().power_defaults.get(&power::normalize_guid_str(setting_guid)).copied()
    }

    fn power_capabilities(&self) -> Option<power::PowerCapabilities> {
        self.state_read().power_caps
    }

    fn hkcu_is_session_user(&self) -> Option<bool> {
        self.state_read().session_user
    }

    fn read_dns_state(&self, guid: Option<&str>) -> Result<crate::tools::dns_config::DnsState> {
        let st = self.state_read();
        match (&st.dns, guid) {
            (Some(d), None) => Ok(d.clone()),
            (Some(d), Some(g)) if d.guid == g => Ok(d.clone()),
            _ => Err(WinBlastError::TweakFailed("the network adapter is not there".into())),
        }
    }

    fn write_dns_servers(&self, guid: &str, v4: &[String], v6: &[String]) -> Result<()> {
        self.take_injected_error()?;
        let mut st = self.state_write();
        let ignored = st.dns_ignores_writes;
        match &mut st.dns {
            Some(d) if d.guid == guid => {
                if !ignored {
                    (d.v4, d.v6) = (v4.to_vec(), v6.to_vec());
                }
                Ok(())
            }
            _ => Err(WinBlastError::TweakFailed("the network adapter is not there".into())),
        }
    }

    fn write_doh_server(
        &self,
        ip: &str,
        doh: Option<&crate::tools::dns_config::DohServer>,
    ) -> Result<()> {
        self.take_injected_error()?;
        if let Some(d) = &mut self.state_write().dns {
            match doh {
                Some(s) => d.doh.insert(ip.to_string(), s.clone()),
                None => d.doh.remove(ip),
            };
        }
        Ok(())
    }

    fn test_dns_lookup(&self) -> bool {
        !self.state_read().dns_lookup_fails
    }

    fn system_protection(&self) -> Option<bool> {
        self.state_read().system_protection
    }

    fn set_system_protection(&self, on: bool) -> Result<()> {
        self.take_injected_error()?;
        self.state_write().system_protection = Some(on);
        Ok(())
    }

    fn is_remote_session(&self) -> bool {
        self.state_read().remote_session
    }

    fn service_dependents(&self, services: &[&str]) -> HashMap<String, Vec<String>> {
        let st = self.state_read();
        services
            .iter()
            .filter_map(|s| {
                let k = s.to_lowercase();
                Some((k.clone(), st.service_dependents.get(&k)?.clone()))
            })
            .collect()
    }

    fn write_power_setting_index(
        &self,
        scheme_guid: Option<&str>,
        subgroup_guid: &str,
        setting_guid: &str,
        ac: Option<u32>,
        dc: Option<u32>,
        _unhide: bool,
    ) -> Result<()> {
        self.take_injected_error()?;
        if let Some(sg) = scheme_guid {
            let _ = power::parse_guid(sg)?;
        }
        let _ = power::parse_guid(subgroup_guid)?;
        let _ = power::parse_guid(setting_guid)?;
        let mut st = self.state_write();
        let scheme = scheme_guid
            .map(power::normalize_guid_str)
            .unwrap_or_else(|| st.active_power_scheme.clone());
        let sub = power::normalize_guid_str(subgroup_guid);
        let set = power::normalize_guid_str(setting_guid);
        let key = (scheme.clone(), sub.clone(), set.clone());
        let (mut cur_ac, mut cur_dc) = st.power_settings.get(&key).copied().unwrap_or((100, 100));
        if let Some(a) = ac {
            cur_ac = a;
        }
        if let Some(d) = dc {
            cur_dc = d;
        }
        st.power_settings.insert(key, (cur_ac, cur_dc));
        if scheme == st.active_power_scheme
            && sub == parking::SUB_PROCESSOR
            && matches!(
                set.as_str(),
                parking::CPMINCORES
                    | parking::CPMAXCORES
                    | parking::CPMINCORES1
                    | parking::CPMAXCORES1
            )
        {
            let snap = parking::ParkingSnapshot {
                scheme: None,
                min_ac: st
                    .power_settings
                    .get(&(scheme.clone(), sub.clone(), parking::CPMINCORES.to_string()))
                    .map(|&(a, _)| a)
                    .unwrap_or(st.core_parking.min_cores_ac_pct),
                min_dc: st
                    .power_settings
                    .get(&(scheme.clone(), sub.clone(), parking::CPMINCORES.to_string()))
                    .map(|&(_, d)| d)
                    .unwrap_or(st.core_parking.min_cores_dc_pct),
                max_ac: st
                    .power_settings
                    .get(&(scheme.clone(), sub.clone(), parking::CPMAXCORES.to_string()))
                    .map(|&(a, _)| a)
                    .unwrap_or(st.core_parking.max_cores_ac_pct),
                max_dc: st
                    .power_settings
                    .get(&(scheme.clone(), sub.clone(), parking::CPMAXCORES.to_string()))
                    .map(|&(_, d)| d)
                    .unwrap_or(st.core_parking.max_cores_dc_pct),
                min1: st
                    .power_settings
                    .get(&(
                        scheme.clone(),
                        sub.clone(),
                        parking::CPMINCORES1.to_string(),
                    ))
                    .copied(),
                max1: st
                    .power_settings
                    .get(&(
                        scheme.clone(),
                        sub.clone(),
                        parking::CPMAXCORES1.to_string(),
                    ))
                    .copied(),
            };
            Self::sync_parking_in_state(&mut st, &snap);
        }
        st.ops.push(SandboxOp::PowerCfgSet {
            scheme,
            subgroup: sub,
            setting: set,
            ac,
            dc,
        });
        Ok(())
    }

    fn query_hibernation_status(&self) -> HibernationStatus {
        self.state_read().hibernation.clone()
    }

    fn set_hibernation_enabled(&self, enable: bool) -> Result<HibernationStatus> {
        self.take_injected_error()?;
        let mut st = self.state_write();
        st.hibernation.hibernation_enabled = enable;
        st.hibernation.hiberfile_present = enable;
        if !enable {
            st.hibernation.fast_startup_enabled = false;
        }
        Ok(st.hibernation.clone())
    }

    fn set_usb_root_hub_power_saving(&self, disable_power_saving: bool) -> Result<usize> {
        self.take_injected_error()?;
        const USB_SUBGROUP: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
        const USB_SELECTIVE_SUSPEND: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";
        let mut st = self.state_write();
        let scheme = st.active_power_scheme.clone();
        let key = (
            scheme.clone(),
            USB_SUBGROUP.to_string(),
            USB_SELECTIVE_SUSPEND.to_string(),
        );
        let ac_val = if disable_power_saving { 0 } else { 1 };
        let (_, prev_dc) = st.power_settings.get(&key).copied().unwrap_or((1, 1));
        st.power_settings.insert(key, (ac_val, prev_dc));
        st.ops.push(SandboxOp::PowerCfgSet {
            scheme,
            subgroup: USB_SUBGROUP.to_string(),
            setting: USB_SELECTIVE_SUSPEND.to_string(),
            ac: Some(ac_val),
            dc: None,
        });
        Ok(4)
    }

    fn get_service_start_type(&self, service_name: &str) -> Option<u32> {
        self.state_read()
            .services
            .get(&service_name.trim().to_lowercase())
            .copied()
    }

    fn set_service_start_type(&self, service_name: &str, start_type: u32) -> Result<()> {
        self.take_injected_error()?;
        let clean = service_name.trim();
        if clean.is_empty() || clean.contains(['\\', '/', '\0']) || clean == ".." {
            return Err(WinBlastError::invalid_input(format!(
                "Invalid Windows service name '{}'",
                service_name
            )));
        }
        if start_type > 4 {
            return Err(WinBlastError::invalid_input(format!(
                "Unsupported service start type {}",
                start_type
            )));
        }
        if start_type == 4 && startup::is_protected_core_service(clean) {
            return Err(WinBlastError::service(
                5,
                format!(
                    "Refused to disable protected OS critical service '{}'",
                    clean
                ),
            ));
        }
        let key = clean.to_lowercase();
        let mut st = self.state_write();
        if !st.services.contains_key(&key) {
            if start_type == 3 || start_type == 4 {
                return Ok(());
            }
            return Err(WinBlastError::registry(
                2,
                format!("Sandbox service absent: {}", clean),
            ));
        }
        st.services.insert(key, start_type);
        if let Some(ls) = st
            .live_services
            .iter_mut()
            .find(|s| s.service_name.eq_ignore_ascii_case(clean))
        {
            ls.start_type = start_type;
            if start_type == 4 {
                ls.is_running = false;
            } else if start_type == 2 && !ls.is_protected_core {
                ls.is_running = true;
            }
        }
        st.ops.push(SandboxOp::ServiceSet {
            name: clean.to_string(),
            start_type,
        });
        Ok(())
    }

    fn load_task_cache(&self) -> TaskCache {
        let tasks = self.state_read().tasks.clone();
        TaskCache::from_map(tasks, true)
    }

    fn get_task_enabled(&self, task_path: &str) -> Option<bool> {
        let norm = normalize_task_path(task_path);
        let st = self.state_read();
        if let Some(&en) = st.tasks.get(&norm) {
            return Some(en);
        }
        let space_variant = format!("{} ", norm);
        let mut hits: Vec<(&String, &bool)> = st
            .tasks
            .iter()
            .filter(|(k, _)| k.starts_with(&space_variant))
            .collect();
        hits.sort_by(|a, b| a.0.cmp(b.0));
        hits.first().map(|(_, &en)| en)
    }

    fn set_scheduled_task_enabled(&self, task_path: &str, enable: bool) -> Result<()> {
        self.take_injected_error()?;
        let norm = normalize_task_path(task_path);
        let mut st = self.state_write();
        let target_key = if st.tasks.contains_key(&norm) {
            Some(norm)
        } else {
            let space_variant = format!("{} ", norm);
            let mut hits: Vec<String> = st
                .tasks
                .keys()
                .filter(|k| k.starts_with(&space_variant))
                .cloned()
                .collect();
            hits.sort();
            hits.into_iter().next()
        };
        let Some(actual_key) = target_key else {
            if !enable {
                return Ok(());
            }
            return Err(WinBlastError::TweakFailed(format!(
                "Sandbox scheduled task absent: {}",
                task_path
            )));
        };
        st.tasks.insert(actual_key, enable);
        st.ops.push(SandboxOp::TaskSet {
            path: task_path.to_string(),
            enable,
        });
        Ok(())
    }

    fn load_appx_cache(&self) -> AppxCache {
        let pkgs = self.state_read().appx_packages.clone();
        AppxCache::from_packages(pkgs)
    }

    fn remove_appx_package(&self, package_family: &str) -> Result<()> {
        self.take_injected_error()?;
        let clean = package_family.trim().to_lowercase();
        if clean.is_empty() {
            return Err(WinBlastError::NotInstalled("empty AppX package name".to_string()));
        }
        if features_apps::classify_appx_package(&clean) == AppxSafetyTier::ProtectedCore {
            return Err(WinBlastError::AppX(format!(
                "Refused to remove protected Windows core package '{}'",
                package_family.trim()
            )));
        }
        let mut st = self.state_write();
        if Self::remove_appx_family_in_state(&mut st, &clean, package_family) == 0 {
            // Same as the real runner: nothing matched, so nothing was removed.
            return Err(WinBlastError::NotInstalled(format!(
                "AppX package {} is not installed",
                package_family.trim()
            )));
        }
        Ok(())
    }

    fn read_hosts_file(&self) -> Option<String> {
        Some(self.state_read().hosts_content.clone())
    }

    fn write_hosts_file(&self, content: &str) -> Result<()> {
        self.take_injected_error()?;
        self.state_write().hosts_content = content.to_string();
        Ok(())
    }

    fn block_telemetry_hosts(&self, hosts: &[&str]) -> Result<usize> {
        self.take_injected_error()?;
        let mut st = self.state_write();
        let (updated, added) =
            crate::executor::ps_runner::block_telemetry_hosts_in_content(&st.hosts_content, hosts);
        st.hosts_content = updated;
        st.ops.push(SandboxOp::BlockHosts { added });
        Ok(added)
    }

    fn list_restore_points(&self) -> Result<Vec<RestorePoint>> {
        Ok(self.state_read().restore_points.clone())
    }

    fn create_restore_point(&self, description: &str) -> Result<()> {
        self.take_injected_error()?;
        let mut st = self.state_write();
        let seq = st.restore_points.len() as u32 + 1;
        st.restore_points.push(RestorePoint {
            sequence_number: seq,
            description: description.to_string(),
            creation_time: Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        });
        st.ops
            .push(SandboxOp::CreateRestorePoint(description.to_string()));
        Ok(())
    }

    fn detect_cpu(&self) -> CpuInfo {
        self.state_read().cpu_info.clone()
    }

    fn detect_gpus(&self) -> Vec<DetectedGpu> {
        self.state_read().gpus.clone()
    }

    fn set_gpu_msi_mode(
        &self,
        pnp_instance_id: &str,
        enable: bool,
        priority: u32,
    ) -> std::io::Result<()> {
        if let Err(e) = self.take_injected_error() {
            return Err(std::io::Error::other(e.to_string()));
        }
        let mut st = self.state_write();
        for g in &mut st.gpus {
            if g.pnp_instance_id == pnp_instance_id {
                g.msi_enabled = enable;
                g.interrupt_priority = priority.clamp(1, 3);
            }
        }
        st.ops.push(SandboxOp::GpuMsi {
            pnp_id: pnp_instance_id.to_string(),
            enable,
            priority,
        });
        Ok(())
    }

    fn is_hags_enabled(&self) -> bool {
        self.state_read().hags_enabled
    }

    fn set_hags(&self, enable: bool) -> std::io::Result<()> {
        if let Err(e) = self.take_injected_error() {
            return Err(std::io::Error::other(e.to_string()));
        }
        let mut st = self.state_write();
        st.hags_enabled = enable;
        st.ops.push(SandboxOp::SetHags(enable));
        Ok(())
    }

    fn is_mpo_disabled(&self) -> bool {
        self.state_read().mpo_disabled
    }

    fn set_mpo_disabled(&self, disable: bool) -> std::io::Result<()> {
        if let Err(e) = self.take_injected_error() {
            return Err(std::io::Error::other(e.to_string()));
        }
        let mut st = self.state_write();
        st.mpo_disabled = disable;
        st.ops.push(SandboxOp::SetMpo(disable));
        Ok(())
    }

    fn detect_core_parking(&self) -> CoreParkingState {
        self.state_read().core_parking.clone()
    }

    fn get_power_overlay(&self) -> Result<String> {
        Ok(self.state_read().power_overlay.clone())
    }

    fn set_power_overlay(&self, guid: &str) -> Result<()> {
        self.take_injected_error()?;
        let _ = power::parse_guid(guid)?;
        self.state_write().power_overlay = power::normalize_guid_str(guid);
        Ok(())
    }

    fn gpu_power_limits(&self) -> Result<crate::modes::thermal_modes::GpuPowerLimits> {
        self.state_read()
            .gpu_power
            .ok_or_else(|| WinBlastError::Hardware("No adjustable GPU power limit".into()))
    }

    fn set_gpu_power_limit(&self, watts: u32) -> Result<()> {
        self.take_injected_error()?;
        let mut st = self.state_write();
        let l = st
            .gpu_power
            .as_mut()
            .ok_or_else(|| WinBlastError::Hardware("No adjustable GPU power limit".into()))?;
        let w = watts as f32;
        if w < l.min_w || w > l.max_w {
            return Err(WinBlastError::invalid_input(format!("{watts} W is outside the GPU's range")));
        }
        l.current_w = w;
        Ok(())
    }

    fn gpu_fan_control(&self) -> Option<Option<u32>> {
        self.state_read().gpu_fan
    }

    fn set_gpu_fan(&self, pct: Option<u32>) -> Result<()> {
        self.take_injected_error()?;
        match self.state_write().gpu_fan.as_mut() {
            Some(f) => {
                *f = pct;
                Ok(())
            }
            None => Err(WinBlastError::Hardware("No adjustable graphics card fan".into())),
        }
    }

    fn auto_mode_probe(&self) -> (Option<f32>, Option<f32>) {
        self.state_read().auto_probe
    }

    fn read_clocks(&self) -> crate::hardware::clocks::Clocks {
        self.state_read().clocks.clone()
    }

    fn vendor_fan_control(&self) -> Option<crate::modes::thermal_modes::VendorFan> {
        self.state_read().vendor_fan
    }

    fn set_vendor_fan_mode(
        &self,
        kind: crate::modes::thermal_modes::VendorKind,
        mode: u32,
    ) -> Result<()> {
        self.take_injected_error()?;
        let mut st = self.state_write();
        match st.vendor_fan.as_mut() {
            Some(v) if v.kind == kind => {
                v.mode = mode;
                Ok(())
            }
            _ => Err(WinBlastError::Hardware("No supported vendor fan interface".into())),
        }
    }

    fn unpark_all_cores(&self) -> Result<()> {
        self.take_injected_error()?;
        let mut st = self.state_write();
        let snap = parking::ParkingSnapshot {
            scheme: None,
            min_ac: 100,
            min_dc: 100,
            max_ac: 100,
            max_dc: 100,
            min1: Some((100, 100)),
            max1: Some((100, 100)),
        };
        Self::sync_parking_in_state(&mut st, &snap);
        st.ops.push(SandboxOp::UnparkCores);
        Ok(())
    }

    fn restore_stock_parking(&self) -> Result<()> {
        self.take_injected_error()?;
        let mut st = self.state_write();
        // The sandbox has no factory-default table, so this exercises the documented fallback.
        let snap = parking::stock_parking_snapshot_with(None, |_| None);
        Self::sync_parking_in_state(&mut st, &snap);
        st.ops.push(SandboxOp::RestoreParking);
        Ok(())
    }

    fn apply_parking_snapshot(&self, snap: &parking::ParkingSnapshot) -> Result<()> {
        self.take_injected_error()?;
        let mut st = self.state_write();
        let target = snap.scheme.as_deref().map(power::normalize_guid_str);
        match target {
            Some(scheme) if scheme != st.active_power_scheme => {
                // Snapshot belongs to a plan that is no longer active: restore into that plan only.
                let sub = parking::SUB_PROCESSOR.to_string();
                let mut put = |set: &str, v: Option<(u32, u32)>| {
                    if let Some(v) = v {
                        st.power_settings
                            .insert((scheme.clone(), sub.clone(), set.to_string()), v);
                    }
                };
                put(parking::CPMINCORES, Some((snap.min_ac, snap.min_dc)));
                put(parking::CPMAXCORES, Some((snap.max_ac, snap.max_dc)));
                put(parking::CPMINCORES1, snap.min1);
                put(parking::CPMAXCORES1, snap.max1);
            }
            _ => Self::sync_parking_in_state(&mut st, snap),
        }
        Ok(())
    }

    fn capture_latency(&self) -> LatencySnapshot {
        self.state_read().latency_snapshot.clone()
    }

    fn boot_records(&self) -> Vec<crate::tools::prove::BootRecord> {
        self.state_read().boot_records.clone()
    }

    fn run_latency_benchmark(&self, stage: &str) -> LatencyBenchmarkSnapshot {
        let st = self.state_read();
        if stage.eq_ignore_ascii_case("AFTER") {
            st.latency_benchmark_after.clone()
        } else {
            st.latency_benchmark_before.clone()
        }
    }

    fn create_metrics_sampler(&self, _max_history: usize) -> Box<dyn MetricsSampler> {
        Box::new(SandboxMetricsSampler {
            inner: Arc::clone(&self.inner),
            tick: 0.0,
        })
    }

    fn scan_clean_targets(&self) -> Vec<CleanTargetScan> {
        self.state_read().clean_targets.clone()
    }

    fn execute_clean_targets(&self, kinds: &[CleanTargetKind]) -> Result<CleanExecutionReport> {
        self.take_injected_error()?;
        let mut st = self.state_write();
        let mut report = CleanExecutionReport::default();
        for &kind in kinds {
            if let Some(target) = st.clean_targets.iter_mut().find(|t| t.kind == kind) {
                let freed = target.reclaimable_bytes;
                let files = target.file_count;
                target.reclaimable_bytes = 0;
                target.file_count = 0;
                report.total_freed_bytes += freed;
                report.total_deleted_files += files;
                report.results.push(CleanTargetResult {
                    kind,
                    freed_bytes: freed,
                    deleted_files: files,
                    skipped_locked: 0,
                    error: None,
                });
            }
        }
        st.ops.push(SandboxOp::CleanExecuted {
            targets: report.results.len(),
            freed_bytes: report.total_freed_bytes,
        });
        Ok(report)
    }

    fn list_installed_appx_detailed(&self) -> Vec<InstalledAppxPackage> {
        let cache = self.load_appx_cache();
        let empty_prov = HashSet::new();
        features_apps::list_installed_appx_from_cache_with_provisioned(&cache, Some(&empty_prov))
    }

    fn remove_appx_batch(&self, families: &[String], _remove_provisioned: bool) -> Result<usize> {
        self.take_injected_error()?;
        if families.is_empty() {
            return Ok(0);
        }
        let mut validated = Vec::with_capacity(families.len());
        for f in families {
            let clean = features_apps::validate_appx_family(f)?;
            validated.push(clean.to_string());
        }
        let mut st = self.state_write();
        let mut removed = 0usize;
        for f in &validated {
            removed += Self::remove_appx_family_in_state(&mut st, &f.to_lowercase(), f);
        }
        if removed == 0 {
            return Err(WinBlastError::AppX(
                "No matching installed or provisioned AppX packages were removed.".to_string(),
            ));
        }
        Ok(removed)
    }

    fn list_optional_features(&self) -> Result<Vec<WindowsOptionalFeature>> {
        let st = self.state_read();
        if !st.elevated {
            return Err(WinBlastError::ElevationRequired(
                "Optional feature scan requires Administrator privileges".to_string(),
            ));
        }
        Ok(st.optional_features.clone())
    }

    fn set_optional_feature(
        &self,
        name: &str,
        kind: OptionalFeatureKind,
        enable: bool,
    ) -> Result<FeatureInstallState> {
        self.take_injected_error()?;
        let clean = features_apps::validate_feature_name(name)?;
        let mut st = self.state_write();
        let new_state = if enable {
            FeatureInstallState::Enabled
        } else {
            FeatureInstallState::Disabled
        };
        if let Some(f) = st
            .optional_features
            .iter_mut()
            .find(|f| optional_feature_matches(&f.name, clean))
        {
            f.state = new_state;
        } else {
            st.optional_features.push(WindowsOptionalFeature {
                name: clean.to_string(),
                display_name: clean.to_string(),
                description: "Sandbox feature".to_string(),
                kind,
                state: new_state,
                is_curated_bloat: false,
            });
        }
        st.ops.push(SandboxOp::FeatureSet {
            name: clean.to_string(),
            kind,
            enable,
        });
        Ok(new_state)
    }

    fn check_onedrive_kfm_active(&self) -> Option<String> {
        self.state_read().onedrive_kfm_path.clone()
    }

    fn list_game_profiles(&self) -> Vec<crate::tools::game_profiles::GameProfile> {
        // Same source of truth as the real backend: IFEO CpuPriorityClass == 3 (High).
        let mut profiles = crate::tools::game_profiles::GameProfile::catalog();
        for p in &mut profiles {
            p.is_applied = self.reg_get_dword("HKLM", &p.perf_options_path(), "CpuPriorityClass") == Some(3);
        }
        profiles
    }

    fn set_game_profile(&self, profile: &crate::tools::game_profiles::GameProfile, apply: bool) -> std::result::Result<bool, String> {
        self.take_injected_error().map_err(|e| e.to_string())?;
        let dir = self.temp_dir.path.join("game_profiles");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let _ = dir;
        let path = profile.perf_options_path();
        if apply {
            self.reg_set_dword("HKLM", &path, "CpuPriorityClass", 3).map_err(|e| e.to_string())?;
        } else {
            self.reg_delete_value("HKLM", &path, "CpuPriorityClass").map_err(|e| e.to_string())?;
        }
        Ok(apply)
    }

    fn read_game_overlay(&self) -> crate::tools::game_overlay::GameOverlaySettings {
        std::fs::read(self.temp_dir.path.join("game_overlay.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn set_game_overlay(
        &self,
        setting: crate::tools::game_overlay::OverlaySetting,
        value: bool,
    ) -> std::result::Result<crate::tools::game_overlay::GameOverlaySettings, String> {
        use crate::tools::game_overlay::OverlaySetting;
        self.take_injected_error().map_err(|e| e.to_string())?;
        let mut s = self.read_game_overlay();
        match setting {
            OverlaySetting::GameBarDisabled => s.game_bar_disabled = value,
            OverlaySetting::DvrDisabled => s.game_dvr_background_recording_disabled = value,
            OverlaySetting::GameModeEnabled => s.game_mode_enabled = value,
        }
        let json = serde_json::to_vec(&s).map_err(|e| e.to_string())?;
        std::fs::write(self.temp_dir.path.join("game_overlay.json"), json).map_err(|e| e.to_string())?;
        Ok(s)
    }

    fn scan_game_prereqs(&self) -> Vec<crate::tools::game_prereqs::GamePrerequisiteItem> {
        crate::tools::game_prereqs::catalog_undetected()
    }

    fn install_game_prereq(&self, item: &mut crate::tools::game_prereqs::GamePrerequisiteItem) -> std::result::Result<String, String> {
        self.take_injected_error().map_err(|e| e.to_string())?;
        item.installed = true;
        item.installed_version = Some("sandbox".into());
        item.state = crate::tools::game_prereqs::PrereqInstallState::Installed;
        item.status_message = "Sandbox: runtime install simulated".into();
        Ok(item.status_message.clone())
    }

    fn probe_game_telemetry(&self) -> crate::tools::gaming_stats::LiveGameTelemetry {
        crate::tools::gaming_stats::LiveGameTelemetry::default()
    }

    fn probe_network(&self) -> crate::tools::network_diag::NetworkDiagnostics {
        crate::tools::network_diag::NetworkDiagnostics::default()
    }

    fn network_action(&self, action: &crate::tools::network_diag::NetAction) -> std::result::Result<String, String> {
        self.take_injected_error().map_err(|e| e.to_string())?;
        Ok(format!("Sandbox: {action:?} simulated"))
    }

    fn run_repair_task(&self, id: &str) -> std::result::Result<String, String> {
        self.take_injected_error().map_err(|e| e.to_string())?;
        if crate::tools::windows_repair::RepairTask::all().iter().any(|t| t.id == id) {
            Ok(format!("Sandbox: repair task '{id}' simulated"))
        } else {
            Err(format!("Unknown repair task '{id}'"))
        }
    }

    fn run_perf_benchmark(&self) -> crate::tools::performance_tests::BenchmarkScore {
        crate::tools::performance_tests::BenchmarkScore::default()
    }

    fn scan_fault_report(&self) -> crate::tools::diagnostics::FaultDiagnosticsReport {
        crate::tools::diagnostics::FaultDiagnosticsReport::default()
    }

    fn fault_remediation(
        &self,
        action: crate::tools::diagnostics::FaultAction,
        _report: &crate::tools::diagnostics::FaultDiagnosticsReport,
    ) -> std::result::Result<String, String> {
        self.take_injected_error().map_err(|e| e.to_string())?;
        Ok(format!("Sandbox: {action:?} simulated"))
    }

    fn assess_system_health(&self) -> crate::tools::automation::SystemHealthAssessment {
        use crate::tools::automation::{OverallHealthGrade, SystemHealthAssessment};
        SystemHealthAssessment {
            score: 100,
            overall_score: 100,
            overall_grade: OverallHealthGrade::Optimal,
            grade: OverallHealthGrade::Optimal,
            telemetry_leak_grade: "Sandbox".into(),
            dpc_latency_grade: "Sandbox".into(),
            bloat_services_grade: "Sandbox".into(),
            gaming_latency_score: 100,
            privacy_score: 100,
            storage_hygiene_score: 100,
            memory_efficiency_score: 100,
            detected_issues: Vec::new(),
            recommended_actions: Vec::new(),
            timestamp: chrono::Utc::now().to_rfc3339(),
        }
    }

    fn ram_snapshot(&self) -> crate::core::ram::MemorySnapshot {
        self.state_read().ram.snapshot()
    }

    fn ram_processes(&self) -> std::result::Result<Vec<crate::core::ram::ProcessMemory>, String> {
        Ok(self.state_read().ram.processes.clone())
    }

    fn ram_foreground_pid(&self) -> Option<u32> {
        self.state_read().ram.foreground
    }

    fn ram_run_area(&self, area: crate::core::ram::MemoryArea) -> crate::core::ram::AreaRun {
        let mut st = self.state_write();
        let run = st.ram.run_area(area);
        if matches!(run, crate::core::ram::AreaRun::Done { .. }) {
            st.ops.push(SandboxOp::RamArea(area));
        }
        run
    }

    fn ram_trim_process(&self, pid: u32, exe_path: Option<&str>) -> std::result::Result<(), String> {
        let mut st = self.state_write();
        st.ram.trim(pid, exe_path)?;
        st.ops.push(SandboxOp::RamTrim(pid));
        Ok(())
    }

    fn ram_facts(&self) -> crate::core::ram::RamFacts {
        self.state_read().ram.facts.clone()
    }

    fn maintenance_task_xml(
        &self,
        kind: crate::tools::automation::MaintenanceTaskKind,
    ) -> std::result::Result<Option<String>, String> {
        let path = self.temp_dir.path.join("maintenance_tasks").join(kind.task_name());
        Ok(std::fs::read_to_string(path).ok())
    }

    fn restore_task_xml(&self, name: &str, xml: &str) -> std::result::Result<(), String> {
        let dir = self.temp_dir.path.join("maintenance_tasks");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(name), xml).map_err(|e| e.to_string())
    }

    fn list_maintenance_tasks(&self) -> Vec<crate::tools::automation::MaintenanceTaskStatus> {
        use crate::tools::automation::{MaintenanceTaskKind, MaintenanceTaskStatus};
        let dir = self.temp_dir.path.join("maintenance_tasks");
        MaintenanceTaskKind::all()
            .iter()
            .map(|k| MaintenanceTaskStatus {
                kind: *k,
                is_installed: dir.join(k.task_name()).exists(),
                task_name: k.task_name().to_string(),
                schedule: format!("{} {}", k.schedule_frequency(), k.trigger_time()),
                last_run_result: None,
            })
            // As on Windows: the old memory purge is listed only while it is installed.
            .filter(|t| t.is_installed || t.kind != MaintenanceTaskKind::DailyMemoryPurge)
            .collect()
    }

    fn set_maintenance_task(
        &self,
        kind: crate::tools::automation::MaintenanceTaskKind,
        install: bool,
    ) -> std::result::Result<(), String> {
        let dir = self.temp_dir.path.join("maintenance_tasks");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let marker = dir.join(kind.task_name());
        if install {
            if kind == crate::tools::automation::MaintenanceTaskKind::DailyMemoryPurge {
                return Err("The daily memory purge is no longer installed.".into());
            }
            std::fs::write(&marker, format!("<Task><!-- sandbox {} --></Task>", kind.task_name()))
                .map_err(|e| e.to_string())
        } else {
            match std::fs::remove_file(&marker) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.to_string()),
            }
        }
    }

    fn scan_driver_updates(&self) -> Vec<crate::hardware::driver_update::DriverUpdateItem> {
        vec![crate::hardware::driver_update::create_sandbox_test_item()]
    }

    fn probe_bios_info(&self) -> crate::hardware::bios::BiosSystemInfo {
        crate::hardware::bios::BiosSystemInfo::default()
    }

    fn install_driver(
        &self,
        item: &mut crate::hardware::driver_update::DriverUpdateItem,
        _staging_dir: &std::path::Path,
    ) -> std::result::Result<String, String> {
        self.take_injected_error().map_err(|e| e.to_string())?;
        item.current_version = item.latest_version.clone();
        item.state = crate::hardware::driver_update::DriverUpdateState::Installed;
        item.status_message = "Sandbox: driver install simulated".to_string();
        Ok(item.status_message.clone())
    }

    fn backup_driver_package(
        &self,
        item: &crate::hardware::driver_update::DriverUpdateItem,
    ) -> std::result::Result<std::path::PathBuf, String> {
        let dir = self.temp_dir.path.join("driver_backup").join(&item.id);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    fn probe_disk_report(&self) -> crate::hardware::disks::DiskSubsystemReport {
        // The sandbox has no physical disks: report none instead of probing the host.
        crate::hardware::disks::DiskSubsystemReport::default()
    }

    fn read_thermal_snapshot(&self) -> crate::hardware::thermal::SystemThermalSnapshot {
        self.state_read().thermal_snapshot.clone()
    }

    fn run_trim_all(&self) -> Result<String> {
        self.take_injected_error()?;
        Ok("Sandbox: ReTrim simulated for all fixed volumes".to_string())
    }

    fn uninstall_onedrive_safe(&self) -> Result<String> {
        self.take_injected_error()?;
        if let Some(kfm) = self.state_read().onedrive_kfm_path.clone() {
            return Err(WinBlastError::TweakFailed(format!(
                "Blocked OneDrive uninstall: Known Folder Move active ({})",
                kfm
            )));
        }
        Ok("OneDrive uninstalled safely in sandbox.".to_string())
    }

    fn remove_edge_preserve_webview2(&self) -> Result<String> {
        self.take_injected_error()?;
        Ok("Microsoft Edge uninstalled in sandbox (WebView2 preserved).".to_string())
    }

    fn winget_install_package(&self, package_id: &str) -> Result<String> {
        self.take_injected_error()?;
        let clean = features_apps::validate_winget_package_id(package_id)?;
        Ok(format!("Installed {} (Sandbox)", clean))
    }

    fn list_startup_entries(&self) -> Result<Vec<StartupEntry>> {
        Ok(self.state_read().startup_entries.clone())
    }

    fn set_startup_entry_enabled(&self, entry: &StartupEntry, enable: bool) -> Result<()> {
        self.take_injected_error()?;
        if entry.policy_locked {
            return Err(WinBlastError::TweakFailed(format!(
                "Startup entry '{}' is policy locked.",
                entry.name
            )));
        }
        let mut st = self.state_write();
        if let Some(s) = st.startup_entries.iter_mut().find(|e| e.id == entry.id) {
            if s.policy_locked {
                return Err(WinBlastError::TweakFailed("Policy locked".to_string()));
            }
            s.enabled = enable;
        }
        st.ops.push(SandboxOp::StartupToggled {
            id: entry.id.clone(),
            enable,
        });
        Ok(())
    }

    fn set_startup_entry_enabled_by_id(&self, id: &str, enable: bool) -> Result<()> {
        self.take_injected_error()?;
        let mut st = self.state_write();
        let entry = st
            .startup_entries
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or_else(|| {
                WinBlastError::TweakFailed(format!("Startup entry '{}' not found", id))
            })?;
        if entry.policy_locked {
            return Err(WinBlastError::TweakFailed("Policy locked".to_string()));
        }
        entry.enabled = enable;
        st.ops.push(SandboxOp::StartupToggled {
            id: id.to_string(),
            enable,
        });
        Ok(())
    }

    fn list_live_services(&self) -> Result<Vec<LiveServiceInfo>> {
        Ok(self.state_read().live_services.clone())
    }

    fn list_live_tasks(&self) -> Vec<LiveScheduledTaskInfo> {
        let cache = self.load_task_cache();
        startup::list_live_tasks_from_cache(&cache)
    }

    fn run_scheduled_task(&self, task_path: &str) -> Result<()> {
        self.take_injected_error()?;
        let norm = normalize_task_path(task_path);
        let st = self.state_read();
        let space_variant = format!("{} ", norm);
        let exists =
            st.tasks.contains_key(&norm) || st.tasks.keys().any(|k| k.starts_with(&space_variant));
        if !exists {
            return Err(WinBlastError::ScheduledTask(format!(
                "Scheduled task '{}' does not exist in sandbox",
                task_path
            )));
        }
        Ok(())
    }

    fn restart_explorer_safely(&self) -> Result<String> {
        self.take_injected_error()?;
        self.state_write().ops.push(SandboxOp::ExplorerRestarted);
        Ok("Explorer restarted safely in sandbox.".to_string())
    }

    fn broadcast_shell_settings_changed(&self) {
        self.state_write().ops.push(SandboxOp::SettingsBroadcast);
    }

    fn run_live_step(&self, step: &crate::executor::live_effect::LiveStep) -> Result<()> {
        self.state_write().ops.push(SandboxOp::Live(step.clone()));
        Ok(())
    }

    fn service_keeps_running(&self, service_name: &str) -> bool {
        self.state_read().stubborn_services.contains(&service_name.to_lowercase())
    }

    fn explorer_is_copying(&self) -> bool {
        self.state_read().explorer_copying
    }

    fn request_system_reboot(&self) -> Result<()> {
        self.take_injected_error()?;
        self.state_write().ops.push(SandboxOp::RebootRequested);
        Ok(())
    }

    fn install_layout(&self) -> Option<crate::tools::installer::InstallLayout> {
        let root = &self.temp_dir.path;
        Some(crate::tools::installer::InstallLayout {
            exe: root.join("Program Files").join("WinBlast0").join("winblast0.exe"),
            shortcut: root.join("Start Menu").join("Programs").join("WinBlast Optimizer.lnk"),
            data_dir: root.join("ProgramData").join("WinBlast0"),
            settings_dir: Some(root.join("LocalAppData").join("WinBlast0")),
            park: root.join("Temp"),
        })
    }

    fn install_program_file(&self, from: &std::path::Path, to: &std::path::Path) -> Result<()> {
        self.take_injected_error()?;
        self.inside_sandbox(to)?;
        if from == to {
            return Ok(());
        }
        if !self.state_read().install.signed.contains(from) {
            return Err(WinBlastError::Install(format!(
                "the program file is not a signed WinBlast0 release ({})",
                from.display()
            )));
        }
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::copy(from, to)?;
        Ok(())
    }

    fn create_shortcut(&self, link: &std::path::Path, target: &std::path::Path, description: &str) -> Result<()> {
        self.take_injected_error()?;
        self.inside_sandbox(link)?;
        if let Some(dir) = link.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(link, format!("{}\n{description}", target.display()))?;
        Ok(())
    }

    fn remove_path(&self, path: &std::path::Path) -> Result<crate::core::install::Removal> {
        use crate::core::install::Removal;
        self.take_injected_error()?;
        self.inside_sandbox(path)?;
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            return Ok(Removal::Absent);
        };
        // Files in use are moved aside and deleted at the next restart, as on Windows.
        let park = self.temp_dir.path.join("Temp");
        let mut parked = 0;
        let in_use: Vec<PathBuf> = self.state_read().install.in_use.iter().filter(|p| p.starts_with(path)).cloned().collect();
        for file in in_use {
            if !file.exists() {
                continue;
            }
            std::fs::create_dir_all(&park)?;
            let aside = park.join(format!("WinBlast0-removed-{parked}-{}", file.file_name().unwrap_or_default().to_string_lossy()));
            std::fs::rename(&file, &aside)?;
            let mut st = self.state_write();
            st.install.in_use.remove(&file);
            st.install.in_use.insert(aside.clone());
            st.install.at_restart.push(aside);
            parked += 1;
        }
        if meta.is_dir() {
            std::fs::remove_dir_all(path)?;
        } else if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(Removal::Removed { parked })
    }

    fn remove_startup_tasks(&self) -> Result<usize> {
        self.take_injected_error()?;
        Ok(std::mem::take(&mut self.state_write().install.startup_tasks))
    }
}

impl SandboxEnv {
    /// The sandbox only ever touches files in its own folder.
    fn inside_sandbox(&self, path: &std::path::Path) -> Result<()> {
        if path.starts_with(&self.temp_dir.path) {
            Ok(())
        } else {
            Err(WinBlastError::Install(format!("{} is outside the sandbox", path.display())))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sandbox_core_parking_labels_metrics_and_power_sync() {
        let sbx = SandboxEnv::new();
        let cp = sbx.detect_core_parking();
        assert_eq!(cp.cores[0].core_type_label, "P-Core");
        assert_eq!(cp.cores[4].core_type_label, "E-Core");
        assert!(cp.on_ac_power);
        assert_eq!(cp.max_cores_dc_pct, 100);

        let mut sampler = sbx.create_metrics_sampler(8);
        let m0 = sampler.sample();
        assert_eq!(m0.core_parked.len(), cp.cores.len());
        assert_eq!(
            m0.core_parked,
            cp.cores.iter().map(|c| c.is_parked).collect::<Vec<_>>()
        );

        sbx.unpark_all_cores().unwrap();
        let cp_unparked = sbx.detect_core_parking();
        assert!(cp_unparked.is_fully_unparked);
        assert_eq!(
            sbx.read_power_setting_index(None, parking::SUB_PROCESSOR, parking::CPMINCORES)
                .unwrap(),
            (100, 100)
        );
        assert_eq!(
            sbx.read_power_setting_index(None, parking::SUB_PROCESSOR, parking::CPMAXCORES)
                .unwrap(),
            (100, 100)
        );

        let m1 = sampler.sample();
        assert!(m1.core_parked.iter().all(|&p| !p));

        sbx.restore_stock_parking().unwrap();
        let cp_stock = sbx.detect_core_parking();
        assert!(!cp_stock.is_fully_unparked);
        assert_eq!(
            sbx.read_power_setting_index(None, parking::SUB_PROCESSOR, parking::CPMINCORES)
                .unwrap(),
            (10, 5)
        );
        assert_eq!(
            sbx.read_power_setting_index(None, parking::SUB_PROCESSOR, parking::CPMAXCORES)
                .unwrap(),
            (100, 100)
        );
    }

    use crate::backup::state_ledger::StateLedger;

    fn temp_ledger(tag: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!(
            "wb_parking_{tag}_{}_{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_file(&p);
        p
    }

    /// Unpark → Undo must restore the exact previous thresholds even after the active plan
    /// changed in between, and must write them into the plan they came from.
    #[test]
    fn test_parking_undo_is_pinned_to_original_plan() {
        let sbx = SandboxEnv::new();
        let plan_a = sbx.get_active_power_scheme().unwrap();
        sbx.apply_parking_snapshot(&parking::ParkingSnapshot {
            scheme: None,
            min_ac: 5,
            min_dc: 5,
            max_ac: 100,
            max_dc: 100,
            min1: Some((5, 5)),
            max1: Some((100, 100)),
        })
        .unwrap();
        let path = temp_ledger("pinned");
        crate::app::run_parking_action(&sbx, &path, crate::app::ParkingAction::UnparkAll).unwrap();
        assert!(sbx.detect_core_parking().is_fully_unparked);

        let ledger = StateLedger::new(&path).unwrap();
        let entry = ledger
            .get_history()
            .unwrap()
            .into_iter()
            .find(|e| e.tweak_id == "cpu_unpark_all")
            .expect("unpark must be recorded");
        let snap = parking::ParkingSnapshot::deserialize(&entry.original_value).unwrap();
        assert_eq!(snap.scheme.as_deref(), Some(plan_a.as_str()));
        assert_eq!((snap.min_ac, snap.min_dc), (5, 5));

        // Same plan: Undo brings parking back.
        crate::executor::engine::rollback_entry_with(&entry, &ledger, &sbx).unwrap();
        let cp = sbx.detect_core_parking();
        assert!(!cp.is_fully_unparked, "Undo of unpark must allow parking again");
        assert_eq!(cp.min_cores_ac_pct, 5);

        // Unpark again, switch plans, then Undo: plan A gets its values back, plan B untouched.
        crate::app::run_parking_action(&sbx, &path, crate::app::ParkingAction::UnparkAll).unwrap();
        let entry2 = ledger
            .get_history()
            .unwrap()
            .into_iter()
            .filter(|e| e.tweak_id == "cpu_unpark_all" && !e.rolled_back)
            .max_by_key(|e| e.id)
            .unwrap();
        let plan_b = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
        sbx.state_write().active_power_scheme = plan_b.to_string();
        sbx.write_power_setting_index(None, parking::SUB_PROCESSOR, parking::CPMINCORES, Some(100), Some(100), false)
            .unwrap();
        crate::executor::engine::rollback_entry_with(&entry2, &ledger, &sbx).unwrap();
        assert_eq!(
            sbx.read_power_setting_index(Some(&plan_a), parking::SUB_PROCESSOR, parking::CPMINCORES)
                .unwrap(),
            (5, 5)
        );
        assert_eq!(
            sbx.read_power_setting_index(Some(plan_b), parking::SUB_PROCESSOR, parking::CPMINCORES)
                .unwrap(),
            (100, 100)
        );
        drop(ledger);
        let _ = std::fs::remove_file(&path);
    }

    /// If the current thresholds cannot be read, nothing is changed and nothing is recorded.
    #[test]
    fn test_parking_action_fails_closed_when_unreadable() {
        let sbx = SandboxEnv::new();
        {
            let mut st = sbx.state_write();
            let scheme = st.active_power_scheme.clone();
            st.power_settings.remove(&(
                scheme,
                parking::SUB_PROCESSOR.to_string(),
                parking::CPMINCORES.to_string(),
            ));
        }
        let before = sbx.detect_core_parking().is_fully_unparked;
        let path = temp_ledger("closed");
        let err = crate::app::run_parking_action(&sbx, &path, crate::app::ParkingAction::UnparkAll)
            .unwrap_err();
        assert!(err.contains("nothing was changed"), "{err}");
        assert_eq!(sbx.detect_core_parking().is_fully_unparked, before);
        let ledger = StateLedger::new(&path).unwrap();
        assert!(ledger.get_history().unwrap().is_empty());
        drop(ledger);
        let _ = std::fs::remove_file(&path);
    }

    /// Restore-stock on an "all awake" plan must actually allow parking again, and is undoable.
    #[test]
    fn test_restore_stock_allows_parking_and_is_undoable() {
        let sbx = SandboxEnv::new();
        sbx.unpark_all_cores().unwrap();
        let path = temp_ledger("stock");
        let msg = crate::app::run_parking_action(&sbx, &path, crate::app::ParkingAction::RestoreStock)
            .unwrap();
        assert!(msg.contains("restored"));
        assert!(!sbx.detect_core_parking().is_fully_unparked);
        let ledger = StateLedger::new(&path).unwrap();
        let e = ledger.get_history().unwrap().into_iter().next().unwrap();
        crate::executor::engine::rollback_entry_with(&e, &ledger, &sbx).unwrap();
        assert!(sbx.detect_core_parking().is_fully_unparked);
        drop(ledger);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_parking_snapshot_legacy_json_and_stock_defaults() {
        let legacy = r#"{"min_ac":10,"min_dc":5,"max_ac":100,"max_dc":100,"min1":null,"max1":null}"#;
        let s = parking::ParkingSnapshot::deserialize(legacy).unwrap();
        assert!(s.scheme.is_none());
        let from_os = parking::stock_parking_snapshot_with(Some("x".into()), |g| {
            (g == parking::CPMINCORES).then_some((0, 10))
        });
        assert_eq!((from_os.min_ac, from_os.min_dc), (0, 10));
        assert_eq!(from_os.min1, Some((0, 10)));
        assert_eq!(from_os.scheme.as_deref(), Some("x"));
        let bogus = parking::stock_parking_snapshot_with(None, |_| Some((500, 500)));
        assert_eq!((bogus.min_ac, bogus.min_dc), parking::FALLBACK_STOCK);
    }
}
