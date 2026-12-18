//! Plain data types and pure helpers that the rest of the program shares.
//!
//! Nothing here may use `app`, `backup`, `executor`, `hardware`, `scanner`, `tools` or `ui_slint`
//! (checked by `tests/layering.rs`). This is the seed of the planned `winblast-model` crate; the
//! old paths (`hardware::gpu::GpuVendor`, `scanner::ScanDetailKind`, ...) re-export these items.

use serde::{Deserialize, Serialize};
use windows::core::GUID;

use crate::core::error::{Result, WinBlastError};

/// Ledger owner of DNS changes.
pub const DNS_LEDGER_ID: &str = "dns_config";

/// Hardware GPU silicon vendor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Unknown,
}

impl GpuVendor {
    pub const fn as_str(self) -> &'static str {
        match self {
            GpuVendor::Nvidia => "NVIDIA",
            GpuVendor::Amd => "AMD",
            GpuVendor::Intel => "Intel",
            GpuVendor::Unknown => "Unknown",
        }
    }
}

/// Structured scan status detail payload for dynamic multi-language UI rendering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScanDetailKind {
    NotApplicableBuild {
        current: u32,
        min_build: u32,
    },
    NotApplicableMaxBuild {
        current: u32,
        max_build: u32,
    },
    NotApplicableEdition {
        edition: String,
        required: String,
    },
    NotApplicableGpu {
        vendor: String,
    },
    RegStringValue {
        value: String,
    },
    RegNotConfiguredStock,
    RegValueRemoved,
    RegValuePresent,
    SubtreeRemoved,
    SubtreePresent,
    BinaryMatch {
        index: usize,
        byte_val: u8,
        mask: u8,
    },
    BinaryTooShort {
        required: usize,
        actual: usize,
    },
    BinaryNotConfigured,
    CompositeSet {
        key: String,
        value: String,
    },
    CompositeNotSet {
        key: String,
    },
    DynCurrent {
        current: u32,
        target: u32,
    },
    DynNotConfigured {
        target: u32,
    },
    PowerIndex {
        ac: u32,
        dc: u32,
    },
    PowerNotExposed {
        err: String,
    },
    PowerUnavailable {
        err: String,
    },
    PowerUnavailableHardware,
    FeatureState {
        state: crate::core::risk::FeatureInstallState,
    },
    FeatureNotRegistered,
    FeatureRequiresAdmin,
    CompoundOptimized {
        optimized: usize,
        total: usize,
    },
    // From registry_scanner:
    DwordOptimized {
        value: u32,
    },
    DwordDefault {
        value: u32,
    },
    DwordCustom {
        value: u32,
        expected: u32,
    },
    DwordDefaultNotConfigured,
    DwordNotConfigured {
        default_val: u32,
        expected: u32,
    },
    DwordUnknownHive {
        hive: String,
    },
    NoGpuAdapter {
        vendor: String,
    },
    // From service_scanner:
    ServiceOptimized {
        mode: u32,
    },
    ServiceCurrent {
        current: u32,
        target: u32,
    },
    ServiceNotInstalled,
    ServiceAbsent,
    /// The service exists (or could not be ruled out) but its start type could not be read.
    ServiceUnreadable,
    // From task_scanner:
    TaskFound {
        active: bool,
    },
    TaskMatched {
        leaf: String,
        active: bool,
    },
    TaskDirect {
        leaf: String,
        active: bool,
    },
    TaskRequiresAdmin,
    TaskQueryError {
        err: String,
    },
    TaskAbsentOptimized,
    TaskAbsentStock,
    // From appx_scanner:
    AppxNoPackage,
    AppxRemovedPs,
    AppxInstalledPs,
    AppxInstalled {
        package: String,
    },
    AppxRemovedOptimized,
}

/// Boost caps measured on this PC by Calibrate (MHz). Used only while the processor and its
/// base clock still match; otherwise the formula applies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FreqCalibration {
    pub cpu: String,
    pub base_mhz: u32,
    pub cool: u32,
    pub balanced: u32,
    pub performance: u32,
}

/// Normalize a GUID string (handles optional `{}` braces and casing) to lowercase dashed format.
pub fn normalize_guid_str(s: &str) -> String {
    s.trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .to_ascii_lowercase()
}

/// Parse a dashed GUID string (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` with optional `{}`).
pub fn parse_guid(s: &str) -> Result<GUID> {
    let clean = normalize_guid_str(s);
    let parts: Vec<&str> = clean.split('-').collect();
    if parts.len() != 5
        || parts[0].len() != 8
        || parts[1].len() != 4
        || parts[2].len() != 4
        || parts[3].len() != 4
        || parts[4].len() != 12
        // Segments are sliced by byte offset below: only ASCII hex digits are valid
        // (a non-ASCII char of the right byte length used to panic).
        || !clean.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
    {
        return Err(WinBlastError::Hardware(format!(
            "Invalid GUID format: {}",
            s
        )));
    }
    let data1 = u32::from_str_radix(parts[0], 16)
        .map_err(|_| WinBlastError::Hardware(format!("Invalid GUID segment: {}", s)))?;
    let data2 = u16::from_str_radix(parts[1], 16)
        .map_err(|_| WinBlastError::Hardware(format!("Invalid GUID segment: {}", s)))?;
    let data3 = u16::from_str_radix(parts[2], 16)
        .map_err(|_| WinBlastError::Hardware(format!("Invalid GUID segment: {}", s)))?;
    let d4_hi = u16::from_str_radix(parts[3], 16)
        .map_err(|_| WinBlastError::Hardware(format!("Invalid GUID segment: {}", s)))?;
    let mut data4 = [0u8; 8];
    data4[0] = (d4_hi >> 8) as u8;
    data4[1] = (d4_hi & 0xFF) as u8;
    for i in 0..6 {
        let byte_str = &parts[4][i * 2..i * 2 + 2];
        data4[2 + i] = u8::from_str_radix(byte_str, 16)
            .map_err(|_| WinBlastError::Hardware(format!("Invalid GUID hex byte: {}", s)))?;
    }
    Ok(GUID::from_values(data1, data2, data3, data4))
}

/// Immutable list of Windows core services that must NEVER be disabled or stopped blindly.
pub const CRITICAL_CORE_SERVICES: &[&str] = &[
    "rpcss",
    "dcomlaunch",
    "rpceptmapper",
    "lsm",
    "samss",
    "wininit",
    "plugplay",
    "power",
    "bfe",
    "mpssvc",
    "profsvc",
    "cryptsvc",
    "winmgmt",
    "eventlog",
    "schedule",
    "dhcp",
    "dnscache",
    "nsi",
    "coremessagingregistrar",
    "brokerinfrastructure",
    "systemeventsbroker",
    "windefend",
    "wdnissvc",
    "sense",
    "securityhealthservice",
    "wscsvc",
    "trustedinstaller",
    "wuauserv",
    "usosvc",
    "waasmedicsvc",
    "gpsvc",
    "vaultsvc",
    "keyiso",
    "usermanager",
    "appinfo",
    "themes",
    "audiosrv",
    "audioendpointbuilder",
    "staterepository",
    "appxsvc",
    "camsvc",
    "timebrokersvc",
    "nlasvc",
    "netprofm",
    "deviceinstall",
    "sppsvc",
    "clipsvc",
    "bits",
];

pub fn is_protected_core_service(service_name: &str) -> bool {
    let lower = service_name.trim().to_ascii_lowercase();
    CRITICAL_CORE_SERVICES
        .iter()
        .any(|c| c.eq_ignore_ascii_case(&lower))
}
