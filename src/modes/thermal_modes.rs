//! Thermal & fan modes (v1.7.2): five user-mode cooling/performance modes.
//!
//! WinBlast0 has no kernel driver, so it cannot set fan RPM directly. Instead every mode moves
//! the Windows/driver/firmware settings that decide how much heat the CPU and GPU make; less heat
//! means the existing fan curve spins the fans slower. Where a supported vendor firmware interface
//! exists (ASUS ATK, Lenovo Legion GameZone) its own fan mode is switched too.
//!
//! Levers run in order of their effect on CPU temperature, biggest first. The value each lever had
//! before WinBlast first touched it is written to the change ledger once (\`thermal_mode\`), so
//! "Default (your Windows settings)" and Undo always restore the user's real originals.

use serde::{Deserialize, Serialize};

use crate::backup::state_ledger::StateLedger;
use crate::backend::SystemBackend;
use crate::core::error::{Result, WinBlastError};
use crate::hardware::parking;

/// Ledger tweak id for every thermal-mode lever change.
pub const LEDGER_ID: &str = "thermal_mode";
/// Ledger action-type prefix (\`ThermalLever:<lever>[@scheme]\`).
pub const ACTION_KIND: &str = "ThermalLever";

pub const PERFBOOSTMODE: &str = "be337238-0d82-4146-a960-4f3749d470c7";
pub const PROCTHROTTLEMAX: &str = "bc5038f7-23e0-4960-96da-33abaf5935ec";
pub const PERFEPP: &str = "36687f9e-e3a5-4dbf-b1dc-15eb381c6863";
pub const SYSCOOLPOL: &str = "94d3a615-a899-4ac5-ae2b-e4d8f634367f";
/// Class 1 (P-core) variants on hybrid CPUs; absent elsewhere (then skipped).
pub const PROCTHROTTLEMAX1: &str = "bc5038f7-23e0-4960-96da-33abaf5935ed";
pub const PERFEPP1: &str = "36687f9e-e3a5-4dbf-b1dc-15eb381c6864";
/// Minimum processor state (%), and its Class 1 variant on hybrid CPUs.
pub const PROCTHROTTLEMIN: &str = "893dee8e-2bef-41e0-89c6-b55d0929964c";
pub const PROCTHROTTLEMIN1: &str = "893dee8e-2bef-41e0-89c6-b55d0929964d";
/// Maximum processor frequency (MHz, 0 = no limit), and its Class 1 variant.
pub const PROCFREQMAX: &str = "75b0ae3f-bce0-45a7-8c89-c9611c25e100";
pub const PROCFREQMAX1: &str = "75b0ae3f-bce0-45a7-8c89-c9611c25e101";

/// Windows 10/11 power-mode overlays (Settings → Power mode). OEM firmware often maps its fan
/// tables to these. Only honoured while the Balanced plan is active.
pub const OVERLAY_BEST_EFFICIENCY: &str = "961cc777-2547-4f9d-8174-7d86181b8a7a";
pub const OVERLAY_BALANCED: &str = "00000000-0000-0000-0000-000000000000";
pub const OVERLAY_BETTER_PERF: &str = "3af9b8d9-7c97-431d-ad78-34a8bfea439f";
pub const OVERLAY_BEST_PERF: &str = "ded574b5-45a0-4f42-8737-46345c09c238";

/// The modes in order of the heat they allow (the derived order). Default is Windows' own
/// settings: it sits outside the ladder that Automatic and the heat guard step along, and ranks
/// next to Max because Windows lets the CPU boost without a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ThermalMode {
    Silent,
    Cool,
    Balanced,
    Performance,
    Default,
    Max,
}

impl ThermalMode {
    /// The ladder Automatic chooses from, coolest first (Default is not on it).
    pub const ALL: [ThermalMode; 5] = [
        ThermalMode::Silent,
        ThermalMode::Cool,
        ThermalMode::Balanced,
        ThermalMode::Performance,
        ThermalMode::Max,
    ];

    /// Stable number stored in the settings file. 0–4 keep their 1.9.0 meaning (2 was
    /// "Balanced = your own settings", which is Default now); the new capped Balanced is 5.
    pub fn from_index(i: i32) -> Option<Self> {
        Some(match i {
            0 => ThermalMode::Silent,
            1 => ThermalMode::Cool,
            2 => ThermalMode::Default,
            3 => ThermalMode::Performance,
            4 => ThermalMode::Max,
            5 => ThermalMode::Balanced,
            _ => return None,
        })
    }

    pub fn index(self) -> usize {
        match self {
            ThermalMode::Silent => 0,
            ThermalMode::Cool => 1,
            ThermalMode::Default => 2,
            ThermalMode::Performance => 3,
            ThermalMode::Max => 4,
            ThermalMode::Balanced => 5,
        }
    }

    /// Position on the ladder; Default counts as Performance's neighbour above.
    fn rung(self) -> usize {
        match self {
            ThermalMode::Silent => 0,
            ThermalMode::Cool => 1,
            ThermalMode::Balanced => 2,
            ThermalMode::Performance => 3,
            ThermalMode::Default | ThermalMode::Max => 4,
        }
    }

    /// i18n key stem (\`ThermalMode<Key>\` / \`ThermalMode<Key>Tip\`).
    pub fn key(self) -> &'static str {
        match self {
            ThermalMode::Silent => "Silent",
            ThermalMode::Cool => "Cool",
            ThermalMode::Balanced => "Balanced",
            ThermalMode::Performance => "Performance",
            ThermalMode::Default => "Default",
            ThermalMode::Max => "Max",
        }
    }

    /// One step cooler on the ladder (Default steps to Performance).
    pub fn cooler(self) -> Self {
        Self::ALL[self.rung().saturating_sub(1)]
    }

    /// One step hotter on the ladder (never Default; Default and Max stay).
    pub fn hotter(self) -> Self {
        match self {
            ThermalMode::Default => ThermalMode::Default,
            _ => Self::ALL[(self.rung() + 1).min(4)],
        }
    }

    /// The highest mode Automatic may use: Default is not on the ladder, its nearest is Balanced.
    pub fn as_ceiling(self) -> Self {
        if self == ThermalMode::Default {
            ThermalMode::Balanced
        } else {
            self
        }
    }

    /// Catalog tweaks whose estimated heat impact is at least this get reverted (manual modes).
    pub fn revert_heat_threshold(self) -> Option<i8> {
        match self {
            ThermalMode::Silent => Some(1),
            ThermalMode::Cool => Some(2),
            _ => None,
        }
    }
}

/// One adjustable setting. Order of [\`Lever::ALL\`] = effect on CPU temperature, biggest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lever {
    /// Processor turbo boost mode.
    Boost,
    /// Maximum processor state (%).
    MaxState,
    /// Boost frequency cap (MHz). Below 100 % max state boost is simply off; the cap keeps boost
    /// but stops it before the steep end of the voltage curve.
    FreqCap,
    /// Windows power mode overlay (OEM fan tables).
    PowerMode,
    /// Energy-performance preference.
    Epp,
    /// Core parking minimum cores.
    Parking,
    /// Minimum processor state (%): 100 % keeps every core at full clock even when idle.
    MinState,
    /// System cooling policy (fans first vs. slow down first).
    CoolingPolicy,
    /// NVIDIA GPU board power limit.
    GpuPower,
    /// Vendor firmware fan mode (ASUS / Lenovo Legion).
    VendorFan,
    /// NVIDIA graphics card fans: full speed in Max, the card's own curve otherwise.
    GpuFan,
}

impl Lever {
    pub const ALL: [Lever; 11] = [
        Lever::Boost,
        Lever::MaxState,
        Lever::FreqCap,
        Lever::PowerMode,
        Lever::Epp,
        Lever::Parking,
        Lever::MinState,
        Lever::GpuPower,
        Lever::VendorFan,
        Lever::GpuFan,
        Lever::CoolingPolicy,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Lever::Boost => "Boost",
            Lever::MaxState => "MaxState",
            Lever::FreqCap => "FreqCap",
            Lever::PowerMode => "PowerMode",
            Lever::Epp => "Epp",
            Lever::Parking => "Parking",
            Lever::MinState => "MinState",
            Lever::CoolingPolicy => "CoolingPolicy",
            Lever::GpuPower => "GpuPower",
            Lever::VendorFan => "VendorFan",
            Lever::GpuFan => "GpuFan",
        }
    }

    /// Estimated (heat, fan, speed) effect of moving this lever toward Silent, -3..=3; shown as dots.
    pub fn impact(self) -> (i8, i8, i8) {
        match self {
            Lever::Boost => (-3, -3, -2),
            Lever::MaxState => (-3, -2, -2),
            Lever::FreqCap => (-3, -2, -1),
            Lever::PowerMode => (-2, -2, -1),
            Lever::Epp => (-2, -1, -1),
            Lever::Parking => (-1, -1, 0),
            Lever::MinState => (-1, -1, 0),
            Lever::CoolingPolicy => (0, -2, -1),
            Lever::GpuPower => (-1, -2, -1),
            Lever::VendorFan => (-1, -3, -1),
            Lever::GpuFan => (0, -3, 0),
        }
    }

    /// Power-setting GUIDs for plan-based levers: the main one first, then optional Class 1
    /// (P-core) variants that only exist on hybrid CPUs.
    pub fn power_settings(self) -> &'static [&'static str] {
        match self {
            Lever::Boost => &[PERFBOOSTMODE],
            Lever::MaxState => &[PROCTHROTTLEMAX, PROCTHROTTLEMAX1],
            Lever::FreqCap => &[PROCFREQMAX, PROCFREQMAX1],
            Lever::Epp => &[PERFEPP, PERFEPP1],
            Lever::Parking => &[parking::CPMINCORES, parking::CPMINCORES1],
            Lever::MinState => &[PROCTHROTTLEMIN, PROCTHROTTLEMIN1],
            Lever::CoolingPolicy => &[SYSCOOLPOL],
            _ => &[],
        }
    }
}

/// Target (AC, DC) value of a plan-based lever in a mode on this PC; \`None\` = Default (restore
/// original).
pub fn power_target(lever: Lever, mode: ThermalMode) -> Option<(u32, u32)> {
    power_target_hw(lever, mode, crate::hardware::profile::HwProfile::get(), calibration().as_ref())
}

pub use crate::core::model::FreqCalibration;

/// What a calibration means for the modes. A trait because [`FreqCalibration`] lives in the core
/// crate, which does not know the hardware profile or the modes.
pub trait CalibrationFit {
    /// Usable on this profile: same processor and base clock, and the caps rise with the mode.
    fn fits(&self, p: &crate::hardware::profile::HwProfile) -> bool;
    /// Boost cap the calibration gives a mode (`None` for modes without a cap).
    fn cap(&self, mode: ThermalMode) -> Option<u32>;
}

impl CalibrationFit for FreqCalibration {
    fn fits(&self, p: &crate::hardware::profile::HwProfile) -> bool {
        self.cpu == p.brand
            && p.base_mhz == Some(self.base_mhz)
            && self.base_mhz <= self.cool
            && self.cool <= self.balanced
            && self.balanced <= self.performance
    }

    fn cap(&self, mode: ThermalMode) -> Option<u32> {
        match mode {
            ThermalMode::Cool => Some(self.cool),
            ThermalMode::Balanced => Some(self.balanced),
            ThermalMode::Performance => Some(self.performance),
            _ => None,
        }
    }
}

static CALIBRATION: std::sync::RwLock<Option<FreqCalibration>> = std::sync::RwLock::new(None);

/// The calibration in use (set from the settings file at start and after Calibrate).
pub fn calibration() -> Option<FreqCalibration> {
    CALIBRATION.read().unwrap_or_else(|p| p.into_inner()).clone()
}

pub fn set_calibration(c: Option<FreqCalibration>) {
    *CALIBRATION.write().unwrap_or_else(|p| p.into_inner()) = c;
}

/// Boost cap of a mode on a given PC: the calibrated value when it fits, else the formula.
pub fn freq_cap_hw(mode: ThermalMode, p: &crate::hardware::profile::HwProfile, cal: Option<&FreqCalibration>) -> Option<u32> {
    if let Some(c) = cal.filter(|c| c.fits(p)) {
        if let Some(v) = c.cap(mode) {
            return Some(v);
        }
    }
    freq_cap_mhz(mode, p.base_mhz)
}

/// [`power_target`] for a given PC. On a laptop the battery (DC) value is one mode cooler, so
/// unplugging runs cooler and longer without the user switching modes.
pub fn power_target_hw(
    lever: Lever,
    mode: ThermalMode,
    p: &crate::hardware::profile::HwProfile,
    cal: Option<&FreqCalibration>,
) -> Option<(u32, u32)> {
    let one = |m: ThermalMode| -> Option<u32> {
        if lever == Lever::FreqCap {
            freq_cap_hw(m, p, cal)
        } else {
            power_target_for(lever, m, p.base_mhz).map(|v| v.0)
        }
    };
    let ac = one(mode)?;
    let dc = if p.form == crate::hardware::profile::FormFactor::Laptop && mode != ThermalMode::Default {
        one(mode.cooler()).unwrap_or(ac)
    } else {
        ac
    };
    Some((ac, dc))
}

/// Boost cap (MHz) of a mode, from the processor's base clock.
///
/// Measured on a Ryzen 5 7600 (base 3.8 GHz, boost 5.1 GHz) under full load on CPUs 2–11:
/// no cap 94.5 °C / 100 % work, 4.8 GHz 87.6 °C / 99.6 %, 4.5 GHz 59.4 °C / 94 %,
/// 4.2 GHz 52.8 °C / 85 %, boost off 47 °C / 67 %. The last few hundred MHz cost 35 °C, so Cool,
/// Balanced and Performance stop before that knee (1.9.0 modes measured: Cool 55 °C / 82 %,
/// Performance 68 °C / 88 %); Balanced sits halfway. Desktop parts boost to about 1.35× base,
/// mobile parts with a low base clock much further (Core Ultra H: base 1.4 GHz, boost 4.8 GHz),
/// so the steps scale with how low the base is. Calibrate replaces these with measured values.
pub fn freq_cap_mhz(mode: ThermalMode, base_mhz: Option<u32>) -> Option<u32> {
    let b = base_mhz.filter(|b| (800..=7000).contains(b))? as f32;
    let (cool, balanced, perf) = if b >= 2800.0 {
        (1.105, 1.155, 1.21)
    } else if b >= 2000.0 {
        (1.35, 1.5, 1.7)
    } else {
        (1.6, 1.9, 2.3)
    };
    let round = |v: f32| ((v / 100.0).round() * 100.0) as u32;
    match mode {
        ThermalMode::Cool => Some(round(b * cool)),
        ThermalMode::Balanced => Some(round(b * balanced)),
        ThermalMode::Performance => Some(round(b * perf)),
        // Silent has boost off anyway; Max runs without a limit.
        ThermalMode::Silent | ThermalMode::Max => Some(0),
        ThermalMode::Default => None,
    }
}

/// [`power_target`] for a given base clock (MHz).
pub fn power_target_for(lever: Lever, mode: ThermalMode, base_mhz: Option<u32>) -> Option<(u32, u32)> {
    use ThermalMode::*;
    if lever == Lever::FreqCap {
        return freq_cap_mhz(mode, base_mhz).map(|v| (v, v));
    }
    let v = match (lever, mode) {
        (_, Default) => return None,
        // 0 = boost off, 3 = efficient boost, 2 = aggressive boost.
        (Lever::Boost, Silent) => 0,
        (Lever::Boost, Cool) => 3,
        (Lever::Boost, Balanced | Performance | Max) => 2,
        // Below 100 % boost is off: Silent runs at base clock, the other modes boost up to their cap.
        (Lever::MaxState, Silent) => 85,
        (Lever::MaxState, Cool | Balanced | Performance | Max) => 100,
        // EPP: 0 = all-out performance, 100 = maximum efficiency.
        (Lever::Epp, Silent) => 85,
        (Lever::Epp, Cool) => 60,
        (Lever::Epp, Balanced) => 35,
        (Lever::Epp, Performance) => 15,
        (Lever::Epp, Max) => 0,
        (Lever::Parking, Silent) => 0,
        (Lever::Parking, Cool) => 10,
        (Lever::Parking, Balanced) => 25,
        (Lever::Parking, Performance) => 50,
        (Lever::Parking, Max) => 100,
        // Clocks may drop when idle in every mode: a CPU held at full clock makes heat for
        // nothing (boost still reacts in microseconds).
        (Lever::MinState, Silent | Cool | Balanced | Performance | Max) => 5,
        // 0 = passive (slow the CPU before spinning fans up), 1 = active (fans first).
        (Lever::CoolingPolicy, Silent | Cool) => 0,
        (Lever::CoolingPolicy, Balanced | Performance | Max) => 1,
        _ => return None,
    };
    Some((v, v))
}

pub fn overlay_target(mode: ThermalMode) -> Option<&'static str> {
    match mode {
        ThermalMode::Silent | ThermalMode::Cool => Some(OVERLAY_BEST_EFFICIENCY),
        ThermalMode::Balanced => Some(OVERLAY_BALANCED),
        ThermalMode::Default => None,
        ThermalMode::Performance => Some(OVERLAY_BETTER_PERF),
        ThermalMode::Max => Some(OVERLAY_BEST_PERF),
    }
}

pub use crate::hardware::nvml::GpuPowerLimits;

pub fn gpu_target_watts(l: &GpuPowerLimits, mode: ThermalMode) -> Option<u32> {
    let w = match mode {
        ThermalMode::Silent => l.default_w * 0.70,
        ThermalMode::Cool => l.default_w * 0.85,
        ThermalMode::Balanced => l.default_w * 0.92,
        ThermalMode::Default => return None,
        ThermalMode::Performance => l.default_w,
        ThermalMode::Max => l.max_w,
    };
    if !w.is_finite() || l.min_w <= 0.0 || l.max_w < l.min_w {
        return None;
    }
    Some(w.clamp(l.min_w, l.max_w).round() as u32)
}

/// A firmware fan interface that WinBlast0 can drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VendorKind {
    /// ASUS ATK WMI throttle thermal policy: 0 balanced, 1 turbo, 2 silent.
    Asus,
    /// Lenovo Legion GameZone smart fan mode: 1 quiet, 2 balanced, 3 performance.
    LenovoLegion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VendorFan {
    pub kind: VendorKind,
    pub mode: u32,
}

pub fn vendor_target(kind: VendorKind, mode: ThermalMode) -> Option<u32> {
    match (kind, mode) {
        (_, ThermalMode::Default) => None,
        (VendorKind::Asus, ThermalMode::Silent | ThermalMode::Cool) => Some(2),
        (VendorKind::Asus, ThermalMode::Balanced | ThermalMode::Performance) => Some(0),
        (VendorKind::Asus, ThermalMode::Max) => Some(1),
        (VendorKind::LenovoLegion, ThermalMode::Silent | ThermalMode::Cool) => Some(1),
        (VendorKind::LenovoLegion, ThermalMode::Balanced | ThermalMode::Performance) => Some(2),
        (VendorKind::LenovoLegion, ThermalMode::Max) => Some(3),
    }
}

/// Original value of one lever, as stored in the ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum LeverValue {
    Power { scheme: String, setting: String, ac: u32, dc: u32 },
    Overlay { guid: String },
    GpuWatts { watts: u32 },
    Vendor { kind: VendorKind, mode: u32 },
    /// `None` = the card's own fan curve.
    GpuFan { pct: Option<u32> },
}

impl LeverValue {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_json(s: &str) -> Option<Self> {
        serde_json::from_str(s).ok()
    }
}

/// Write a lever value back through the backend.
pub fn write_lever(backend: &dyn SystemBackend, v: &LeverValue) -> Result<()> {
    match v {
        LeverValue::Power { scheme, setting, ac, dc } => backend.write_power_setting_index(
            Some(scheme),
            parking::SUB_PROCESSOR,
            setting,
            Some(*ac),
            Some(*dc),
            false,
        ),
        LeverValue::Overlay { guid } => backend.set_power_overlay(guid),
        LeverValue::GpuWatts { watts } => backend.set_gpu_power_limit(*watts),
        LeverValue::Vendor { kind, mode } => backend.set_vendor_fan_mode(*kind, *mode),
        LeverValue::GpuFan { pct } => backend.set_gpu_fan(*pct),
    }
}

/// Ledger rollback entry point (\`ThermalLever:*\`).
pub fn restore_from_ledger(backend: &dyn SystemBackend, original: &str) -> Result<()> {
    let v = LeverValue::from_json(original).ok_or_else(|| {
        WinBlastError::Rollback("Thermal mode entry has no readable original value".to_string())
    })?;
    write_lever(backend, &v)
}

/// What happened to one lever when a mode was applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepStatus {
    Applied,
    Restored,
    AlreadyOriginal,
    Unsupported(String),
    /// Left as it is: it would only work after a restart or sign-out (key of the label text).
    NeedsRestart(&'static str),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Lever key, or \`tweak:<id>\` for a catalog tweak.
    pub what: String,
    pub status: StepStatus,
}

fn open_entries(ledger: &StateLedger) -> Vec<crate::backup::state_ledger::LedgerEntry> {
    ledger
        .get_history()
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.tweak_id == LEDGER_ID && !e.rolled_back)
        .collect()
}

/// Recorded original per open ledger action, read once per mode change.
type Recorded = std::collections::HashMap<String, String>;

fn recorded(ledger: &StateLedger) -> Recorded {
    open_entries(ledger).into_iter().map(|e| (e.action_type, e.original_value)).collect()
}

/// Change one lever: the first time, record the original in the ledger; later changes reuse it.
fn change_lever(
    backend: &dyn SystemBackend,
    ledger: &StateLedger,
    recorded: &Recorded,
    action_type: &str,
    current: impl FnOnce() -> Result<LeverValue>,
    target: LeverValue,
) -> StepStatus {
    let result = if recorded.contains_key(action_type) {
        // The original is already in the ledger; later switches only move the value. A value
        // that is already right is not written again, so switching is quick.
        if current().is_ok_and(|c| c == target) {
            return StepStatus::Applied;
        }
        let _lock = crate::executor::engine::mutation_guard();
        write_lever(backend, &target).map_err(|e| e.to_string())
    } else {
        let current = match current() {
            Ok(v) => v,
            Err(e) => return StepStatus::Unsupported(e.to_string()),
        };
        if current == target {
            return StepStatus::Applied;
        }
        crate::executor::engine::record_then_change(
            Some(ledger),
            LEDGER_ID,
            action_type,
            &current.to_json(),
            &target.to_json(),
            || write_lever(backend, &target),
        )
    };
    match result {
        Ok(()) => StepStatus::Applied,
        Err(e) => StepStatus::Failed(e),
    }
}

/// Apply one lever for `mode` on the plan `scheme` (the active plan). Default is handled by
/// [`restore_originals`].
pub fn apply_lever(
    backend: &dyn SystemBackend,
    ledger: &StateLedger,
    mode: ThermalMode,
    lever: Lever,
    scheme: Option<&str>,
) -> StepStatus {
    apply_lever_with(backend, ledger, &recorded(ledger), mode, lever, scheme)
}

fn apply_lever_with(
    backend: &dyn SystemBackend,
    ledger: &StateLedger,
    recorded: &Recorded,
    mode: ThermalMode,
    lever: Lever,
    scheme: Option<&str>,
) -> StepStatus {
    if mode == ThermalMode::Default {
        return StepStatus::AlreadyOriginal;
    }
    let simple = format!("{ACTION_KIND}:{}", lever.key());
    match lever {
        Lever::PowerMode => match (scheme, overlay_target(mode)) {
            (Some(s), _) if !s.eq_ignore_ascii_case(parking::BALANCED_SCHEME) => {
                StepStatus::Unsupported("needs the Balanced power plan".into())
            }
            (_, Some(target)) => change_lever(
                backend,
                ledger,
                recorded,
                &simple,
                || backend.get_power_overlay().map(|guid| LeverValue::Overlay { guid }),
                LeverValue::Overlay { guid: target.to_string() },
            ),
            _ => StepStatus::AlreadyOriginal,
        },
        Lever::GpuPower => match backend.gpu_power_limits() {
            Ok(l) => match gpu_target_watts(&l, mode) {
                Some(w) => change_lever(
                    backend,
                    ledger,
                    recorded,
                    &simple,
                    || Ok(LeverValue::GpuWatts { watts: l.current_w.round() as u32 }),
                    LeverValue::GpuWatts { watts: w },
                ),
                None => StepStatus::Unsupported("power limit not adjustable".into()),
            },
            Err(e) => StepStatus::Unsupported(e.to_string()),
        },
        Lever::VendorFan => match backend.vendor_fan_control() {
            Some(vf) => match vendor_target(vf.kind, mode) {
                Some(m) => change_lever(
                    backend,
                    ledger,
                    recorded,
                    &simple,
                    || Ok(LeverValue::Vendor { kind: vf.kind, mode: vf.mode }),
                    LeverValue::Vendor { kind: vf.kind, mode: m },
                ),
                None => StepStatus::AlreadyOriginal,
            },
            None => StepStatus::Unsupported("no supported vendor fan interface".into()),
        },
        Lever::GpuFan => {
            // Off in every mode but Max: nothing is asked of the driver unless it was used.
            if mode != ThermalMode::Max && !recorded.contains_key(&simple) {
                return StepStatus::AlreadyOriginal;
            }
            let Some(now) = backend.gpu_fan_control() else {
                return StepStatus::Unsupported("no adjustable graphics card fan".into());
            };
            let target = match mode {
                ThermalMode::Max => LeverValue::GpuFan { pct: Some(100) },
                // Back to what was set before Max.
                _ => match recorded.get(&simple).and_then(|o| LeverValue::from_json(o)) {
                    Some(original) => original,
                    None => return StepStatus::AlreadyOriginal,
                },
            };
            change_lever(
                backend,
                ledger,
                recorded,
                &simple,
                || Ok(LeverValue::GpuFan { pct: now }),
                target,
            )
        }
        _ => {
            let Some(scheme) = scheme else {
                return StepStatus::Unsupported("no active power plan".into());
            };
            let Some((tac, tdc)) = power_target(lever, mode) else {
                return StepStatus::AlreadyOriginal;
            };
            let mut status = StepStatus::Unsupported("setting not present".into());
            for (i, setting) in lever.power_settings().iter().enumerate() {
                let read = || {
                    backend
                        .read_power_setting_index(Some(scheme), parking::SUB_PROCESSOR, setting)
                        .map(|(ac, dc)| LeverValue::Power { scheme: scheme.into(), setting: (*setting).into(), ac, dc })
                };
                let suffix = if i == 0 { String::new() } else { i.to_string() };
                let st = change_lever(
                    backend,
                    ledger,
                    recorded,
                    &format!("{simple}{suffix}@{scheme}"),
                    read,
                    LeverValue::Power { scheme: scheme.into(), setting: (*setting).into(), ac: tac, dc: tdc },
                );
                if i == 0 {
                    status = st;
                } else if matches!(st, StepStatus::Failed(_)) {
                    // Class 1 variants are optional (absent = Unsupported), but a real write
                    // failure is reported.
                    status = st;
                }
            }
            status
        }
    }
}

/// Whether a lever does something on this PC. Checked once at start-up (reads only), so the UI
/// can grey out what this hardware cannot do and say why, instead of failing on a click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    Works,
    /// Accepted by Windows but without effect here (i18n key of the reason).
    NoEffect(&'static str),
    /// Not available here (i18n key of the reason).
    Unsupported(&'static str),
}

impl Capability {
    pub fn reason(self) -> Option<&'static str> {
        match self {
            Capability::Works => None,
            Capability::NoEffect(r) | Capability::Unsupported(r) => Some(r),
        }
    }
}

/// The capability of one lever on a PC (pure apart from the backend reads).
pub fn lever_capability(backend: &dyn SystemBackend, lever: Lever, p: &crate::hardware::profile::HwProfile) -> Capability {
    use crate::hardware::profile::FormFactor;
    match lever {
        Lever::PowerMode => match backend.get_active_power_scheme() {
            Ok(s) if s.eq_ignore_ascii_case(parking::BALANCED_SCHEME) => Capability::Works,
            Ok(_) => Capability::Unsupported("CapNeedsBalancedPlan"),
            Err(_) => Capability::Unsupported("CapNoPlan"),
        },
        Lever::GpuPower => match backend.gpu_power_limits() {
            Ok(l) if gpu_target_watts(&l, ThermalMode::Silent).is_some() => Capability::Works,
            _ => Capability::Unsupported("CapNoGpuLimit"),
        },
        Lever::VendorFan => match backend.vendor_fan_control() {
            Some(_) => Capability::Works,
            None => Capability::Unsupported("CapNoVendorFan"),
        },
        Lever::GpuFan => match backend.gpu_fan_control() {
            Some(_) => Capability::Works,
            None => Capability::Unsupported("CapNoGpuFan"),
        },
        _ => {
            if !p.x86 {
                return Capability::Unsupported("CapNotX86");
            }
            if p.form == FormFactor::VirtualMachine && lever != Lever::CoolingPolicy {
                // The host decides the clocks of a virtual processor.
                return Capability::NoEffect("CapVirtualMachine");
            }
            if lever == Lever::FreqCap && freq_cap_hw(ThermalMode::Cool, p, calibration().as_ref()).is_none() {
                return Capability::Unsupported("CapNoBaseClock");
            }
            let Ok(scheme) = backend.get_active_power_scheme() else {
                return Capability::Unsupported("CapNoPlan");
            };
            let Some(main) = lever.power_settings().first() else {
                return Capability::Unsupported("CapSettingMissing");
            };
            if backend.read_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, main).is_err() {
                return Capability::Unsupported("CapSettingMissing");
            }
            Capability::Works
        }
    }
}

/// Every lever's capability on this PC, in [`Lever::ALL`] order.
pub fn capabilities(backend: &dyn SystemBackend, p: &crate::hardware::profile::HwProfile) -> Vec<(Lever, Capability)> {
    Lever::ALL.iter().map(|&l| (l, lever_capability(backend, l, p))).collect()
}

/// Apply every lever for a mode, biggest CPU-heat effect first. Default puts the recorded
/// originals back: `close` = also close the ledger entries (manual), otherwise they stay open so
/// automatic switching never adds new ledger rows.
pub fn apply_levers(
    backend: &dyn SystemBackend,
    ledger: &StateLedger,
    mode: ThermalMode,
    close: bool,
) -> Vec<Step> {
    if mode == ThermalMode::Default {
        return if close { restore_originals(backend, ledger) } else { write_originals(backend, ledger) };
    }
    let scheme = backend.get_active_power_scheme().ok();
    let recorded = recorded(ledger);
    Lever::ALL
        .iter()
        .map(|&lever| Step {
            what: lever.key().into(),
            status: apply_lever_with(backend, ledger, &recorded, mode, lever, scheme.as_deref()),
        })
        .collect()
}

fn lever_of(action_type: &str) -> String {
    action_type
        .split_once(':')
        .map(|(_, t)| t.split('@').next().unwrap_or(t).trim_end_matches(|c: char| c.is_ascii_digit()).to_string())
        .unwrap_or_default()
}

/// Write every recorded original back without closing its ledger entry (Default chosen by the
/// heat guard or at launch).
pub fn write_originals(backend: &dyn SystemBackend, ledger: &StateLedger) -> Vec<Step> {
    let mut entries = open_entries(ledger);
    entries.sort_by_key(|e| std::cmp::Reverse(e.id));
    let mut steps: Vec<Step> = Vec::new();
    for e in &entries {
        // Lock per write, not around the whole loop: GPU/vendor writes start processes.
        let _lock = crate::executor::engine::mutation_guard();
        let status = match restore_from_ledger(backend, &e.original_value) {
            Ok(()) => StepStatus::Restored,
            Err(err) => StepStatus::Failed(err.to_string()),
        };
        push_step(&mut steps, lever_of(&e.action_type), status);
    }
    if steps.is_empty() {
        steps.push(Step { what: "All".into(), status: StepStatus::AlreadyOriginal });
    }
    steps
}

/// One step per lever: Class 1 variants fold into their lever; a failure wins.
fn push_step(steps: &mut Vec<Step>, what: String, status: StepStatus) {
    if let Some(s) = steps.iter_mut().find(|s| s.what == what) {
        if matches!(status, StepStatus::Failed(_)) {
            s.status = status;
        }
    } else {
        steps.push(Step { what, status });
    }
}

/// Roll back every recorded thermal-mode lever change (newest first) to the user's originals.
pub fn restore_originals(backend: &dyn SystemBackend, ledger: &StateLedger) -> Vec<Step> {
    let mut entries = open_entries(ledger);
    entries.sort_by_key(|e| std::cmp::Reverse(e.id));
    let mut steps: Vec<Step> = Vec::new();
    for e in &entries {
        let _lock = crate::executor::engine::mutation_guard();
        let status = match crate::executor::engine::rollback_entry_unchecked(e, ledger, backend) {
            Ok(()) => StepStatus::Restored,
            Err(err) => StepStatus::Failed(err.to_string()),
        };
        push_step(&mut steps, lever_of(&e.action_type), status);
    }
    if steps.is_empty() {
        steps.push(Step { what: "All".into(), status: StepStatus::AlreadyOriginal });
    }
    steps
}

/// Catalog tweaks to revert for a cooling mode: applied ones whose heat impact meets the mode's
/// threshold, hottest first (ties broken by id for a stable order).
pub fn heat_tweaks_to_revert(
    mode: ThermalMode,
    applied: &[String],
    heat: impl Fn(&str) -> i8,
) -> Vec<String> {
    let Some(min) = mode.revert_heat_threshold() else {
        return Vec::new();
    };
    let mut v: Vec<(i8, String)> = applied
        .iter()
        .map(|id| (heat(id), id.clone()))
        .filter(|(h, _)| *h >= min)
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    v.into_iter().map(|(_, id)| id).collect()
}

// ── Automatic mode ──────────────────────────────────────────────────────────

/// Input used by the automatic governor, shown to the user. The load is that of the processor or
/// the graphics card, whichever is busier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AutoInput {
    /// A trustworthy CPU temperature (°C) plus smoothed load (%).
    Temperature { cpu_c: f32, load_pct: f32 },
    /// No trustworthy CPU sensor: smoothed load (%) only.
    Load { load_pct: f32 },
}

/// Busier of processor and graphics card (%).
pub fn system_load(cpu: f32, gpu: Option<f32>) -> f32 {
    let clean = |v: f32| if v.is_finite() { v.clamp(0.0, 100.0) } else { 0.0 };
    clean(cpu).max(clean(gpu.unwrap_or(0.0)))
}

pub use crate::hardware::thermal::trusted_cpu_temp;

/// What the clocks tell Automatic.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ClockVerdict {
    /// Load the clocks show (%, smoothed); 0 when no clock is read.
    pub load_pct: f32,
    /// The processor is held back while busy (its clock dropped or Windows reports a limit).
    pub cpu_throttled: bool,
    /// The graphics card is held back while busy (its clock dropped or the driver says so).
    pub gpu_throttled: bool,
}

impl ClockVerdict {
    pub fn throttled(&self) -> bool {
        self.cpu_throttled || self.gpu_throttled
    }
}

/// Turns clock readings into load and throttling for Automatic.
///
/// * Clocks as load: a graphics card that runs near its top clock while it has work, and a
///   processor that boosts while it is busy, count as load. A game that keeps one core busy shows
///   little total CPU load, but its clock stays high. Short boosts (opening a window) are smoothed
///   away, and an idle card whose clock stays high (some multi-monitor setups) does not count.
/// * Throttling: while busy, a clock that stays [`ClockWatch::DROP`] or more below its own peak in
///   this mode for [`ClockWatch::HOLD_S`] means heat or power holds it back; so does a graphics
///   driver that reports a heat slowdown, or Windows reporting a CPU performance limit below
///   [`ClockWatch::LIMIT_PCT`]. Automatic then steps one mode cooler, as for a hot CPU.
///
/// After a mode switch the peaks start again ([`ClockWatch::reset`]): a cooler mode lowers the
/// clocks on purpose, which is not throttling.
#[derive(Debug, Clone, Default)]
pub struct ClockWatch {
    cpu_peak: Option<f32>,
    gpu_peak: Option<f32>,
    cpu_low_s: f32,
    gpu_low_s: f32,
    /// Seconds since the last reset; nothing counts as a drop before [`Self::SETTLE_S`].
    settled_s: f32,
    load_ema: Option<f32>,
}

impl ClockWatch {
    /// A clock below this share of its peak counts as dropped.
    pub const DROP: f32 = 0.80;
    /// Seconds a drop must last.
    pub const HOLD_S: f32 = 3.0;
    /// Seconds after a reset before drops count.
    pub const SETTLE_S: f32 = 5.0;
    /// Load (%) from which a device counts as busy for throttling.
    pub const BUSY_PCT: f32 = 50.0;
    /// Windows' `% Performance Limit` below this while busy counts as throttling.
    pub const LIMIT_PCT: f32 = 90.0;
    /// Graphics load (%) from which its clock counts as load.
    pub const GPU_WORK_PCT: f32 = 15.0;
    /// Total CPU load (%) at which a boosting processor counts fully.
    pub const CPU_WORK_PCT: f32 = 25.0;

    /// Forget the peaks (call after each mode switch).
    pub fn reset(&mut self) {
        *self = Self { load_ema: self.load_ema, ..Self::default() };
    }

    /// One reading: `cpu_load` and `gpu_load` in %, `elapsed_s` since the previous reading.
    pub fn push(
        &mut self,
        clocks: &crate::hardware::clocks::Clocks,
        cpu_load: f32,
        gpu_load: Option<f32>,
        elapsed_s: f32,
    ) -> ClockVerdict {
        let dt = if elapsed_s.is_finite() { elapsed_s.clamp(0.0, 10.0) } else { 0.0 };
        self.settled_s += dt;
        let clean = |v: f32| if v.is_finite() { v.clamp(0.0, 100.0) } else { 0.0 };
        let cpu_load = clean(cpu_load);
        let gpu_load = gpu_load.map(clean);
        let settled = self.settled_s >= Self::SETTLE_S;

        // CPU: performance relative to the highest boost seen while busy.
        let mut cpu_part = 0.0f32;
        let mut cpu_throttled = false;
        if let Some(c) = clocks.cpu.filter(|c| c.perf_pct.is_finite() && c.perf_pct > 0.0) {
            let busy = cpu_load >= Self::BUSY_PCT;
            if busy {
                self.cpu_peak = Some(self.cpu_peak.map_or(c.perf_pct, |p| p.max(c.perf_pct)));
            }
            let top = self.cpu_peak.unwrap_or(c.perf_pct).max(100.0);
            let weight = (cpu_load / Self::CPU_WORK_PCT).min(1.0);
            cpu_part = (c.perf_pct / top * 100.0).min(100.0) * weight;
            let dropped = busy && self.cpu_peak.is_some_and(|p| c.perf_pct < p * Self::DROP);
            self.cpu_low_s = if dropped && settled { self.cpu_low_s + dt } else { 0.0 };
            let limited = busy && c.limit_pct.is_some_and(|l| l < Self::LIMIT_PCT);
            cpu_throttled = self.cpu_low_s >= Self::HOLD_S || (settled && limited);
        }

        // GPU: clock relative to the higher of its named maximum and the highest clock seen.
        let mut gpu_part = 0.0f32;
        let mut gpu_throttled = false;
        if let Some(g) = clocks.gpu.as_ref().filter(|g| g.mhz.is_finite() && g.mhz > 0.0) {
            let load = gpu_load.unwrap_or(0.0);
            let busy = load >= Self::BUSY_PCT;
            if busy {
                self.gpu_peak = Some(self.gpu_peak.map_or(g.mhz, |p| p.max(g.mhz)));
            }
            let top = g.max_mhz.unwrap_or(0.0).max(self.gpu_peak.unwrap_or(0.0)).max(g.mhz);
            if load >= Self::GPU_WORK_PCT {
                gpu_part = (g.mhz / top * 100.0).min(100.0);
            }
            let dropped = busy && self.gpu_peak.is_some_and(|p| g.mhz < p * Self::DROP);
            self.gpu_low_s = if dropped && settled { self.gpu_low_s + dt } else { 0.0 };
            let driver_says = load >= Self::GPU_WORK_PCT && g.throttled == Some(true);
            gpu_throttled = self.gpu_low_s >= Self::HOLD_S || (settled && driver_says);
        }

        // Smoothed slowly both ways, so a short boost does not count as load.
        let raw = cpu_part.max(gpu_part);
        let load = match self.load_ema {
            Some(prev) => prev + (raw - prev) * 0.35,
            None => raw,
        };
        self.load_ema = Some(load);
        ClockVerdict { load_pct: load, cpu_throttled, gpu_throttled }
    }
}

/// Mode the governor wants, never above \`ceiling\`. Load picks the base mode; a hot CPU forces a
/// step cooler than the current mode, a warm CPU blocks stepping up.
pub fn decide(current: ThermalMode, input: AutoInput, ceiling: ThermalMode) -> ThermalMode {
    decide_with(current, input, ceiling, false)
}

/// [`decide`], plus throttling reported by the clocks ([`ClockWatch`]): it steps one mode cooler
/// like a hot CPU.
pub fn decide_with(current: ThermalMode, input: AutoInput, ceiling: ThermalMode, throttled: bool) -> ThermalMode {
    let load = match input {
        AutoInput::Temperature { load_pct, .. } | AutoInput::Load { load_pct } => load_pct,
    };
    let by_load = if load >= 70.0 {
        ThermalMode::Performance
    } else if load >= 35.0 {
        ThermalMode::Balanced
    } else if load >= 8.0 {
        ThermalMode::Cool
    } else {
        ThermalMode::Silent
    };
    let mut target = by_load.min(ceiling.as_ceiling());
    if let AutoInput::Temperature { cpu_c, .. } = input {
        if cpu_c >= 90.0 {
            target = target.min(current.cooler());
        } else if cpu_c >= 82.0 {
            target = target.min(current);
        }
    }
    if throttled {
        target = target.min(current.cooler());
    }
    target
}

/// Decides when to switch. More load is followed at the second reading, less load only after it
/// stayed low for a while (so a short pause does not make the fans go up and down), and a hot CPU
/// at once.
#[derive(Debug, Clone, Default)]
pub struct AutoGovernor {
    /// Wanted mode and for how many seconds it has been wanted.
    pending: Option<(ThermalMode, f32)>,
    /// The first reading after switching Automatic on applies at once.
    started: bool,
    /// The last switch was because of heat: go up again only as slowly as going down.
    cooled: bool,
    pub load_ema: Option<f32>,
}

impl AutoGovernor {
    /// Seconds a busier mode must be wanted.
    pub const UP_S: f32 = 0.5;
    /// Seconds a calmer mode must be wanted.
    pub const DOWN_S: f32 = 10.0;
    /// Seconds between two switches because of heat.
    pub const HEAT_S: f32 = 5.0;

    /// Feed one load sample (%); returns the smoothed load. Rises faster than it falls.
    pub fn push_load(&mut self, pct: f32) -> f32 {
        let pct = if pct.is_finite() { pct.clamp(0.0, 100.0) } else { 0.0 };
        let v = match self.load_ema {
            Some(prev) => {
                let k = if pct > prev { 0.7 } else { 0.3 };
                prev + (pct - prev) * k
            }
            None => pct,
        };
        self.load_ema = Some(v);
        v
    }

    /// `elapsed_s` = seconds since the previous call, `since_switch_s` = since the last switch.
    pub fn evaluate(
        &mut self,
        current: ThermalMode,
        input: AutoInput,
        ceiling: ThermalMode,
        since_switch_s: f32,
        elapsed_s: f32,
    ) -> Option<ThermalMode> {
        self.evaluate_with(current, input, ceiling, since_switch_s, elapsed_s, false)
    }

    /// [`Self::evaluate`] with throttling from the clocks: it switches like a hot CPU.
    pub fn evaluate_with(
        &mut self,
        current: ThermalMode,
        input: AutoInput,
        ceiling: ThermalMode,
        since_switch_s: f32,
        elapsed_s: f32,
        throttled: bool,
    ) -> Option<ThermalMode> {
        let want = decide_with(current, input, ceiling, throttled);
        let first = !std::mem::replace(&mut self.started, true);
        if want == current {
            self.pending = None;
            return None;
        }
        // The time counts for the direction, not for one mode: a load wobbling around a threshold
        // (Cool, Balanced, Cool ...) would otherwise keep a busier mode forever. Going down, the
        // busiest mode wanted meanwhile is taken.
        let (want, held) = match self.pending {
            Some((m, t)) if (m < current) == (want < current) => {
                (if want < current { want.max(m) } else { want }, t + elapsed_s.max(0.0))
            }
            _ => (want, 0.0),
        };
        self.pending = Some((want, held));
        let hot =
            (throttled || matches!(input, AutoInput::Temperature { cpu_c, .. } if cpu_c >= 90.0)) && want < current;
        let go = if first {
            true
        } else if hot {
            since_switch_s >= Self::HEAT_S
        } else if want > current && !self.cooled {
            held >= Self::UP_S
        } else {
            held >= Self::DOWN_S
        };
        if !go {
            return None;
        }
        self.pending = None;
        self.cooled = hot;
        Some(want)
    }
}

/// Heat guard (1.9.0): protects the CPU in every manual mode, not only in Automatic.
///
/// When the CPU's own sensor stays at or above [`HeatGuard::HOT_C`] it steps one mode cooler
/// (again every [`HeatGuard::STEP_S`] while it stays hot, down to Silent). Once the CPU has been
/// at or below [`HeatGuard::COOL_C`] for [`HeatGuard::RECOVER_S`] it steps back up, one mode at a
/// time, until the mode the user picked is active again. Without a trustworthy temperature it
/// does nothing (it never guesses).
#[derive(Debug, Clone, Default)]
pub struct HeatGuard {
    /// The user's own mode while the guard holds the CPU cooler.
    base: Option<ThermalMode>,
    hot_s: f32,
    cool_s: f32,
}

impl HeatGuard {
    /// Zen 4 runs up to 95 °C and most Intel parts to 100 °C before they throttle themselves;
    /// the guard acts well before that.
    pub const HOT_C: f32 = 88.0;
    pub const COOL_C: f32 = 76.0;
    /// Seconds a hot reading must last (one spike of a boosting core is not heat).
    pub const HOT_HOLD_S: f32 = 2.0;
    /// Seconds between two cooler steps.
    pub const STEP_S: f32 = 5.0;
    /// Seconds of cool CPU before one step back up.
    pub const RECOVER_S: f32 = 30.0;

    /// The user's mode while the guard holds a cooler one.
    pub fn base(&self) -> Option<ThermalMode> {
        self.base
    }

    /// The user picked a mode or switched Automatic on: the guard lets go.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// One reading; returns the mode to switch to, if any.
    pub fn evaluate(
        &mut self,
        current: ThermalMode,
        temp_c: Option<f32>,
        elapsed_s: f32,
        since_switch_s: f32,
    ) -> Option<ThermalMode> {
        // Heat is only believed from a plausible CPU reading; "cool" is any real low value (an idle
        // CPU in a cold room can read below the trusted range, and must still bring the mode back).
        let t = temp_c.filter(|t| t.is_finite() && *t > 0.0)?;
        let dt = elapsed_s.clamp(0.0, 10.0);
        if t >= Self::HOT_C && trusted_cpu_temp(t).is_some() {
            self.cool_s = 0.0;
            self.hot_s += dt;
            if self.hot_s >= Self::HOT_HOLD_S && since_switch_s >= Self::STEP_S && current > ThermalMode::Silent {
                self.base.get_or_insert(current);
                self.hot_s = 0.0;
                return Some(current.cooler());
            }
        } else if t <= Self::COOL_C {
            self.hot_s = 0.0;
            let base = self.base?;
            self.cool_s += dt;
            if self.cool_s >= Self::RECOVER_S && since_switch_s >= Self::RECOVER_S {
                self.cool_s = 0.0;
                let next = current.hotter().min(base);
                if next >= base {
                    self.base = None;
                }
                return (next != current).then_some(next);
            }
        } else {
            self.hot_s = 0.0;
            self.cool_s = 0.0;
        }
        None
    }
}

// ── Real (Win32 / driver / firmware) implementations ─────────────────────────

type GetOverlayFn = unsafe extern "system" fn(*mut windows::core::GUID) -> u32;
type SetOverlayFn = unsafe extern "system" fn(windows::core::GUID) -> u32;

/// Resolve an undocumented powrprof export at runtime (present since Windows 10 1709). A missing
/// export makes the lever "not available" instead of stopping the exe from starting.
fn powrprof_export(name: &'static [u8]) -> Option<unsafe extern "system" fn() -> isize> {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    let module = unsafe { LoadLibraryExW(windows::core::w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
    unsafe { GetProcAddress(module, windows::core::PCSTR(name.as_ptr())) }
}

pub fn real_get_power_overlay() -> Result<String> {
    let f = powrprof_export(b"PowerGetEffectiveOverlayScheme\0")
        .ok_or_else(|| WinBlastError::Hardware("Power mode is not available on this Windows version".into()))?;
    // SAFETY: documented-by-usage signature: DWORD PowerGetEffectiveOverlayScheme(GUID*).
    let f: GetOverlayFn = unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, GetOverlayFn>(f) };
    let mut g = windows::core::GUID::zeroed();
    let rc = unsafe { f(&mut g) };
    if rc != 0 {
        return Err(WinBlastError::Hardware(format!("Power mode is not available (error {rc})")));
    }
    let d = g.data4;
    Ok(format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1, g.data2, g.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
    ))
}

pub fn real_set_power_overlay(guid: &str) -> Result<()> {
    let g = crate::hardware::power::parse_guid(guid)?;
    let f = powrprof_export(b"PowerSetActiveOverlayScheme\0")
        .ok_or_else(|| WinBlastError::Hardware("Power mode is not available on this Windows version".into()))?;
    // SAFETY: DWORD PowerSetActiveOverlayScheme(GUID) by value.
    let f: SetOverlayFn = unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, SetOverlayFn>(f) };
    let rc = unsafe { f(g) };
    if rc != 0 {
        return Err(WinBlastError::Hardware(format!("Could not set the power mode (error {rc})")));
    }
    Ok(())
}

fn nvidia_smi(args: &[&str]) -> Result<String> {
    let out = crate::core::process::SilentCommand::new("nvidia-smi")
        .timeout(std::time::Duration::from_secs(20))
        .args(args)
        .output()
        .map_err(|e| WinBlastError::Hardware(format!("nvidia-smi unavailable: {e}")))?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(WinBlastError::Hardware(format!(
            "nvidia-smi failed: {}",
            if err.is_empty() { text } else { err }
        )));
    }
    Ok(text)
}

/// Parse \`min, default, max, current\` (watts) from nvidia-smi CSV; \`[N/A]\` = not adjustable.
pub fn parse_gpu_power_limits(csv: &str) -> Option<GpuPowerLimits> {
    let line = csv.lines().next()?;
    let v: Vec<f32> = line.split(',').map(|s| s.trim().parse::<f32>().ok()).collect::<Option<_>>()?;
    let [min_w, default_w, max_w, current_w] = <[f32; 4]>::try_from(v).ok()?;
    (min_w > 0.0 && max_w >= min_w && default_w > 0.0 && current_w.is_finite() && current_w > 0.0)
        .then_some(GpuPowerLimits { min_w, default_w, max_w, current_w })
}

/// 0 = not probed, 1 = adjustable, 2 = not available (cached for the session: no repeated
/// nvidia-smi launches on PCs without an adjustable NVIDIA GPU).
static GPU_PL_STATUS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn real_gpu_power_limits() -> Result<GpuPowerLimits> {
    use std::sync::atomic::Ordering;
    if GPU_PL_STATUS.load(Ordering::Relaxed) == 2 {
        return Err(WinBlastError::Hardware("This PC has no adjustable NVIDIA power limit".into()));
    }
    let r = real_gpu_power_limits_uncached();
    match &r {
        Ok(_) => GPU_PL_STATUS.store(1, Ordering::Relaxed),
        // Only a definitive answer is cached: no nvidia-smi, or a GPU that reports [N/A].
        // Timeouts and driver hiccups are retried next time.
        Err(WinBlastError::Hardware(m))
            if (m.contains("unavailable") || m.contains("does not allow"))
                && !m.to_ascii_lowercase().contains("time") =>
        {
            GPU_PL_STATUS.store(2, Ordering::Relaxed)
        }
        Err(_) => {}
    }
    r
}

fn real_gpu_power_limits_uncached() -> Result<GpuPowerLimits> {
    if crate::hardware::nvml::available() {
        return crate::hardware::nvml::power_limits();
    }
    let csv = nvidia_smi(&[
        "-i",
        "0",
        "--query-gpu=power.min_limit,power.default_limit,power.max_limit,power.limit",
        "--format=csv,noheader,nounits",
    ])?;
    parse_gpu_power_limits(&csv)
        .ok_or_else(|| WinBlastError::Hardware("This GPU does not allow changing its power limit".into()))
}

pub fn real_set_gpu_power_limit(watts: u32) -> Result<()> {
    if crate::hardware::nvml::available() {
        return crate::hardware::nvml::set_power_limit(watts);
    }
    nvidia_smi(&["-i", "0", "-pl", &watts.to_string()]).map(|_| ())
}

fn powershell(script: &str) -> Result<String> {
    let out = crate::core::process::SilentCommand::new("powershell.exe")
        .timeout(std::time::Duration::from_secs(20))
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .output()
        .map_err(|e| WinBlastError::Hardware(e.to_string()))?;
    if !out.status.success() {
        return Err(WinBlastError::Hardware(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

const ASUS_THROTTLE_POLICY: u32 = 0x0012_0075;

/// Which firmware fan interface exists: 0 = not probed, 1 = ASUS, 2 = Lenovo Legion, 3 = none.
/// "None" is cached only when the WMI classes are definitely absent, not after a timeout.
static VENDOR_KIND: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Detect a supported firmware fan interface (cached) and read its current mode.
pub fn real_vendor_fan_control() -> Option<VendorFan> {
    use std::sync::atomic::Ordering;
    match VENDOR_KIND.load(Ordering::Relaxed) {
        1 => return read_asus(),
        2 => return read_lenovo(),
        3 => return None,
        _ => {}
    }
    if let Some(v) = read_asus() {
        VENDOR_KIND.store(1, Ordering::Relaxed);
        return Some(v);
    }
    if let Some(v) = read_lenovo() {
        VENDOR_KIND.store(2, Ordering::Relaxed);
        return Some(v);
    }
    let absent = |class: &str| {
        powershell(&format!(
            "if (Get-CimClass -Namespace root/wmi -ClassName {class} -ErrorAction SilentlyContinue) {{ 'yes' }} else {{ 'no' }}"
        ))
        .is_ok_and(|s| s.trim() == "no")
    };
    if absent("AsusAtkWmi_WMNB") && absent("LENOVO_GAMEZONE_DATA") {
        VENDOR_KIND.store(3, Ordering::Relaxed);
    }
    None
}

fn read_asus() -> Option<VendorFan> {
    // ASUS: DSTS returns 0x0001xxxx when the device exists; low bits hold the policy.
    let asus = format!(
        "$o=Get-CimInstance -Namespace root/wmi -ClassName AsusAtkWmi_WMNB -ErrorAction Stop | Select-Object -First 1; (Invoke-CimMethod -InputObject $o -MethodName DSTS -Arguments @{{Device_ID=[uint32]{ASUS_THROTTLE_POLICY}}}).device_status"
    );
    let s = powershell(&asus).ok()?;
    let v = s.lines().last().unwrap_or("").trim().parse::<u32>().ok()?;
    (v & 0x0001_0000 != 0 && (v & 0xFF) <= 2).then_some(VendorFan { kind: VendorKind::Asus, mode: v & 0xFF })
}

fn read_lenovo() -> Option<VendorFan> {
    let lenovo = "$o=Get-CimInstance -Namespace root/wmi -ClassName LENOVO_GAMEZONE_DATA -ErrorAction Stop | Select-Object -First 1; (Invoke-CimMethod -InputObject $o -MethodName GetSmartFanMode).Data";
    let s = powershell(lenovo).ok()?;
    let v = s.lines().last().unwrap_or("").trim().parse::<u32>().ok()?;
    (1..=3).contains(&v).then_some(VendorFan { kind: VendorKind::LenovoLegion, mode: v })
}

pub fn real_set_vendor_fan_mode(kind: VendorKind, mode: u32) -> Result<()> {
    let script = match kind {
        VendorKind::Asus if mode <= 2 => format!(
            "$o=Get-CimInstance -Namespace root/wmi -ClassName AsusAtkWmi_WMNB -ErrorAction Stop | Select-Object -First 1; Invoke-CimMethod -InputObject $o -MethodName DEVS -Arguments @{{Device_ID=[uint32]{ASUS_THROTTLE_POLICY}; Control_status=[uint32]{mode}}} | Out-Null"
        ),
        VendorKind::LenovoLegion if (1..=3).contains(&mode) => format!(
            "$o=Get-CimInstance -Namespace root/wmi -ClassName LENOVO_GAMEZONE_DATA -ErrorAction Stop | Select-Object -First 1; Invoke-CimMethod -InputObject $o -MethodName SetSmartFanMode -Arguments @{{Data=[uint32]{mode}}} | Out-Null"
        ),
        _ => return Err(WinBlastError::invalid_input(format!("Invalid vendor fan mode {mode}"))),
    };
    powershell(&script).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_order_and_steps() {
        assert_eq!(ThermalMode::Silent.cooler(), ThermalMode::Silent);
        assert_eq!(ThermalMode::Max.hotter(), ThermalMode::Max);
        assert_eq!(ThermalMode::from_index(3), Some(ThermalMode::Performance));
        assert_eq!(ThermalMode::from_index(9), None);
        assert_eq!(ThermalMode::from_index(-1), None);
        // Settings written by 1.9.0 keep their meaning: 2 was "your own settings".
        assert_eq!(ThermalMode::from_index(2), Some(ThermalMode::Default));
        assert_eq!(ThermalMode::from_index(5), Some(ThermalMode::Balanced));
        for m in [ThermalMode::Default, ThermalMode::Silent, ThermalMode::Cool, ThermalMode::Balanced, ThermalMode::Performance, ThermalMode::Max] {
            assert_eq!(ThermalMode::from_index(m.index() as i32), Some(m));
        }
        // Default is off the ladder: Automatic never reaches it, the heat guard steps it down.
        assert!(!ThermalMode::ALL.contains(&ThermalMode::Default));
        assert_eq!(ThermalMode::Default.cooler(), ThermalMode::Performance);
        assert_eq!(ThermalMode::Performance.hotter(), ThermalMode::Max);
        assert_eq!(ThermalMode::Cool.hotter(), ThermalMode::Balanced);
        assert_eq!(ThermalMode::Balanced.hotter(), ThermalMode::Performance);
        assert_eq!(ThermalMode::Default.as_ceiling(), ThermalMode::Balanced);
        assert!(ThermalMode::Performance < ThermalMode::Default && ThermalMode::Default < ThermalMode::Max);
    }

    #[test]
    fn levers_are_ordered_by_heat_impact() {
        let heats: Vec<i8> = Lever::ALL.iter().map(|l| l.impact().0).collect();
        for w in heats.windows(2) {
            assert!(w[0] <= w[1], "levers must run biggest CPU-heat effect first: {heats:?}");
        }
    }

    #[test]
    fn power_targets_monotonic_in_heat() {
        // Cooler modes never allow more boost / max state / less efficiency than hotter ones.
        let ms = |m| power_target(Lever::MaxState, m).unwrap().0;
        assert!(ms(ThermalMode::Silent) < ms(ThermalMode::Cool));
        assert!(ms(ThermalMode::Cool) <= ms(ThermalMode::Performance));
        let epp = |m| power_target(Lever::Epp, m).unwrap().0;
        assert!(epp(ThermalMode::Silent) > epp(ThermalMode::Cool));
        assert!(epp(ThermalMode::Performance) > epp(ThermalMode::Max));
        // Balanced sits between Cool and Performance.
        assert!(epp(ThermalMode::Cool) > epp(ThermalMode::Balanced) && epp(ThermalMode::Balanced) > epp(ThermalMode::Performance));
        let park = |m| power_target(Lever::Parking, m).unwrap().0;
        assert!(park(ThermalMode::Cool) < park(ThermalMode::Balanced) && park(ThermalMode::Balanced) < park(ThermalMode::Performance));
        for l in Lever::ALL {
            assert!(power_target(l, ThermalMode::Default).is_none());
        }
    }

    #[test]
    fn freq_caps_step_up_with_the_mode() {
        let r7600 = Some(3800);
        assert_eq!(freq_cap_mhz(ThermalMode::Cool, r7600), Some(4200));
        assert_eq!(freq_cap_mhz(ThermalMode::Performance, r7600), Some(4600));
        assert_eq!(freq_cap_mhz(ThermalMode::Max, r7600), Some(0));
        assert_eq!(freq_cap_mhz(ThermalMode::Balanced, r7600), Some(4400));
        assert_eq!(freq_cap_mhz(ThermalMode::Default, r7600), None);
        // Low-base mobile part: steps still above base and below its boost.
        let lap = Some(1800);
        let cool = freq_cap_mhz(ThermalMode::Cool, lap).unwrap();
        let bal = freq_cap_mhz(ThermalMode::Balanced, lap).unwrap();
        let perf = freq_cap_mhz(ThermalMode::Performance, lap).unwrap();
        assert!(1800 < cool && cool < bal && bal < perf && perf <= 4500, "{cool} {bal} {perf}");
        // Unknown or nonsense base clock: the cap is left alone.
        assert_eq!(freq_cap_mhz(ThermalMode::Cool, None), None);
        assert_eq!(freq_cap_mhz(ThermalMode::Cool, Some(1)), None);
        assert_eq!(power_target_for(Lever::FreqCap, ThermalMode::Cool, r7600), Some((4200, 4200)));
        // Every mode but Silent keeps boost; the cap does the limiting.
        assert!(power_target(Lever::MaxState, ThermalMode::Cool).unwrap().0 == 100);
    }

    #[test]
    fn gpu_targets_clamped() {
        let l = GpuPowerLimits { min_w: 100.0, default_w: 200.0, max_w: 250.0, current_w: 200.0 };
        assert_eq!(gpu_target_watts(&l, ThermalMode::Silent), Some(140));
        assert_eq!(gpu_target_watts(&l, ThermalMode::Max), Some(250));
        assert_eq!(gpu_target_watts(&l, ThermalMode::Balanced), Some(184));
        assert_eq!(gpu_target_watts(&l, ThermalMode::Default), None);
        let tight = GpuPowerLimits { min_w: 180.0, ..l };
        assert_eq!(gpu_target_watts(&tight, ThermalMode::Silent), Some(180));
        assert!(parse_gpu_power_limits("[N/A], [N/A], [N/A], [N/A]").is_none());
        assert_eq!(
            parse_gpu_power_limits("100.00, 200.00, 250.00, 190.50").unwrap().current_w,
            190.5
        );
    }

    fn clocks(cpu_perf: Option<f32>, limit: Option<f32>, gpu: Option<(f32, Option<bool>)>) -> crate::hardware::clocks::Clocks {
        use crate::hardware::clocks::*;
        Clocks {
            cpu: cpu_perf.map(|p| CpuClock { mhz: 38.0 * p, base_mhz: 3800.0, perf_pct: p, limit_pct: limit }),
            gpu: gpu.map(|(mhz, throttled)| GpuClock {
                name: "GPU".into(),
                mhz,
                max_mhz: Some(2800.0),
                throttled,
                source: GpuClockSource::NvidiaDriver,
            }),
        }
    }

    #[test]
    fn gpu_clock_counts_as_load_only_when_the_card_has_work() {
        let mut w = ClockWatch::default();
        // A frame-capped game: 30 % graphics load, clock at the top.
        let v = w.push(&clocks(None, None, Some((2750.0, Some(false)))), 5.0, Some(30.0), 1.0);
        assert!(v.load_pct > 95.0, "{v:?}");
        // Idle desktop with the clock stuck high (multi-monitor): not load.
        let mut w = ClockWatch::default();
        let v = w.push(&clocks(None, None, Some((2750.0, Some(false)))), 2.0, Some(3.0), 1.0);
        assert_eq!(v.load_pct, 0.0);
        assert!(!v.throttled());
    }

    #[test]
    fn a_boosting_cpu_counts_by_how_busy_it_is_and_short_boosts_fade() {
        let mut w = ClockWatch::default();
        // One busy core of twelve: 9 % total load, full boost -> clear load.
        let busy = w.push(&clocks(Some(130.0), Some(100.0), None), 9.0, None, 1.0);
        assert!(busy.load_pct > 30.0, "{busy:?}");
        // Then idle: the smoothed value falls over a few readings, not at once.
        let first = w.push(&clocks(Some(60.0), Some(100.0), None), 1.0, None, 1.0);
        assert!(first.load_pct > 0.5 * busy.load_pct);
        let mut v = first;
        for _ in 0..12 {
            v = w.push(&clocks(Some(60.0), Some(100.0), None), 1.0, None, 1.0);
        }
        assert!(v.load_pct < 5.0, "{v:?}");
    }

    #[test]
    fn a_clock_that_drops_under_load_is_throttling_after_the_hold_time() {
        let mut w = ClockWatch::default();
        // Settle and set the peak while busy.
        for _ in 0..6 {
            assert!(!w.push(&clocks(Some(125.0), Some(100.0), None), 90.0, None, 1.0).throttled());
        }
        // 30 % lower while still busy: throttling only once it lasted HOLD_S.
        let mut seconds = 0;
        while !w.push(&clocks(Some(85.0), Some(100.0), None), 90.0, None, 1.0).cpu_throttled {
            seconds += 1;
            assert!(seconds < 10, "never flagged");
        }
        assert!(seconds as f32 >= ClockWatch::HOLD_S - 1.0);
        // A lower clock with little load is just idling.
        let mut w2 = ClockWatch::default();
        for _ in 0..6 {
            w2.push(&clocks(Some(125.0), None, None), 90.0, None, 1.0);
        }
        for _ in 0..10 {
            assert!(!w2.push(&clocks(Some(60.0), None, None), 10.0, None, 1.0).throttled());
        }
    }

    #[test]
    fn reset_after_a_switch_does_not_count_the_cooler_mode_as_throttling() {
        let mut w = ClockWatch::default();
        for _ in 0..6 {
            w.push(&clocks(Some(125.0), None, Some((2700.0, None))), 90.0, Some(90.0), 1.0);
        }
        w.reset();
        for _ in 0..20 {
            let v = w.push(&clocks(Some(80.0), None, Some((1900.0, None))), 90.0, Some(90.0), 1.0);
            assert!(!v.throttled(), "{v:?}");
        }
    }

    #[test]
    fn driver_and_windows_limits_count_once_settled_and_busy() {
        let mut w = ClockWatch::default();
        let gpu_hot = clocks(None, None, Some((2400.0, Some(true))));
        assert!(!w.push(&gpu_hot, 10.0, Some(80.0), 1.0).gpu_throttled, "not before SETTLE_S");
        for _ in 0..5 {
            w.push(&gpu_hot, 10.0, Some(80.0), 1.0);
        }
        assert!(w.push(&gpu_hot, 10.0, Some(80.0), 1.0).gpu_throttled);
        assert!(!w.push(&gpu_hot, 10.0, Some(2.0), 1.0).gpu_throttled, "idle card");
        let mut w = ClockWatch::default();
        let limited = clocks(Some(70.0), Some(60.0), None);
        for _ in 0..6 {
            w.push(&limited, 80.0, None, 1.0);
        }
        assert!(w.push(&limited, 80.0, None, 1.0).cpu_throttled);
        assert!(!w.push(&limited, 20.0, None, 1.0).cpu_throttled, "not busy");
    }

    #[test]
    fn throttling_steps_one_mode_cooler_like_heat() {
        use ThermalMode::*;
        let busy = AutoInput::Load { load_pct: 95.0 };
        assert_eq!(decide_with(Performance, busy, Max, false), Performance);
        assert_eq!(decide_with(Performance, busy, Max, true), Balanced);
        let mut g = AutoGovernor::default();
        assert_eq!(g.evaluate_with(Performance, busy, Max, 60.0, 1.0, false), None);
        // Throttling switches after HEAT_S since the last switch, without the DOWN_S wait.
        assert_eq!(g.evaluate_with(Performance, busy, Max, 1.0, 1.0, true), None);
        assert_eq!(g.evaluate_with(Performance, busy, Max, AutoGovernor::HEAT_S, 1.0, true), Some(Balanced));
    }

    #[test]
    fn decide_respects_ceiling_and_heat() {
        use ThermalMode::*;
        assert_eq!(decide(Balanced, AutoInput::Load { load_pct: 90.0 }, Performance), Performance);
        assert_eq!(decide(Balanced, AutoInput::Load { load_pct: 90.0 }, Cool), Cool);
        assert_eq!(decide(Balanced, AutoInput::Load { load_pct: 2.0 }, Max), Silent);
        // Hot CPU: one step cooler than now even under heavy load.
        assert_eq!(
            decide(Performance, AutoInput::Temperature { cpu_c: 93.0, load_pct: 95.0 }, Max),
            Balanced
        );
        // Warm CPU: no stepping up.
        assert_eq!(
            decide(Cool, AutoInput::Temperature { cpu_c: 84.0, load_pct: 95.0 }, Max),
            Cool
        );
        assert!(trusted_cpu_temp(17.0).is_none());
        assert_eq!(trusted_cpu_temp(55.0), Some(55.0));
        assert!(trusted_cpu_temp(f32::NAN).is_none());
    }

    #[test]
    fn governor_follows_load_up_within_seconds_and_down_slowly() {
        use ThermalMode::*;
        let mut g = AutoGovernor::default();
        let busy = AutoInput::Load { load_pct: 90.0 };
        let idle = AutoInput::Load { load_pct: 2.0 };
        // The first reading after switching on applies at once.
        assert_eq!(g.evaluate(Cool, busy, Max, 0.0, 1.0), Some(Performance));
        // Calm for less than DOWN_S: stays; a busy moment in between starts the wait again.
        for _ in 0..9 {
            assert_eq!(g.evaluate(Performance, idle, Max, 99.0, 1.0), None);
        }
        assert_eq!(g.evaluate(Performance, busy, Max, 99.0, 1.0), None);
        let mut steps = 0;
        while g.evaluate(Performance, idle, Max, 99.0, 1.0).is_none() {
            steps += 1;
            assert!(steps < 20);
        }
        assert_eq!(steps, 10, "10 s of calm after the first calm reading");
        // Up again on the second busy reading, no matter how recent the last switch was.
        assert_eq!(g.evaluate(Silent, busy, Max, 0.0, 1.0), None);
        assert_eq!(g.evaluate(Silent, busy, Max, 0.0, 1.0), Some(Performance));
        // Samples a quarter second apart still need half a second.
        for _ in 0..2 {
            assert_eq!(g.evaluate(Silent, busy, Max, 0.0, 0.25), None);
        }
        assert_eq!(g.evaluate(Silent, busy, Max, 0.0, 0.25), Some(Performance));
    }

    #[test]
    fn governor_steps_down_when_the_load_wobbles_around_a_threshold() {
        use ThermalMode::*;
        let mut g = AutoGovernor::default();
        let at = |load_pct| AutoInput::Temperature { cpu_c: 55.0, load_pct };
        assert_eq!(g.evaluate(Performance, at(90.0), Max, 99.0, 1.0), None);
        // 30 % wants Cool, 40 % wants Balanced: both are calmer than Performance.
        let mut seconds = 0;
        let got = loop {
            let load = if seconds % 2 == 0 { 30.0 } else { 40.0 };
            if let Some(m) = g.evaluate(Performance, at(load), Max, 99.0, 1.0) {
                break m;
            }
            seconds += 1;
            assert!(seconds < 20, "stuck in Performance");
        };
        assert_eq!(got, Balanced, "the busier of the two");
        assert!(seconds as f32 >= AutoGovernor::DOWN_S);
    }

    #[test]
    fn governor_cools_at_once_and_comes_back_slowly() {
        use ThermalMode::*;
        let mut g = AutoGovernor::default();
        let warm = AutoInput::Temperature { cpu_c: 70.0, load_pct: 95.0 };
        let hot = AutoInput::Temperature { cpu_c: 95.0, load_pct: 95.0 };
        assert_eq!(g.evaluate(Performance, warm, Performance, 99.0, 1.0), None);
        assert_eq!(g.evaluate(Performance, hot, Performance, 99.0, 1.0), Some(Balanced));
        // Not another step before the first one could work.
        assert_eq!(g.evaluate(Balanced, hot, Performance, 1.0, 1.0), None);
        assert_eq!(g.evaluate(Balanced, hot, Performance, 5.0, 1.0), Some(Cool));
        // Cooled down: no jump straight back up.
        assert_eq!(g.evaluate(Cool, warm, Performance, 2.0, 1.0), None);
        let mut waited = 1;
        while g.evaluate(Cool, warm, Performance, 60.0, 1.0).is_none() {
            waited += 1;
            assert!(waited < 20);
        }
        assert!(waited >= 10, "{waited}");
    }

    #[test]
    fn load_is_the_busier_of_cpu_and_gpu_and_rises_faster_than_it_falls() {
        assert_eq!(system_load(10.0, Some(95.0)), 95.0);
        assert_eq!(system_load(40.0, None), 40.0);
        assert_eq!(system_load(f32::NAN, Some(f32::INFINITY)), 0.0);
        let mut g = AutoGovernor::default();
        assert_eq!(g.push_load(0.0), 0.0);
        let up = g.push_load(100.0);
        assert!((up - 70.0).abs() < 0.01);
        let down = g.push_load(0.0);
        assert!((down - 49.0).abs() < 0.01);
        assert!(g.push_load(f32::NAN).is_finite());
    }

    #[test]
    fn gpu_fan_runs_full_only_in_max_and_goes_back_exactly() {
        for original in [None, Some(42)] {
            let (sbx, ledger) = sbx_ledger();
            sbx.state_write().gpu_fan = Some(original);
            let fan = || sbx.gpu_fan_control().unwrap();
            for m in [ThermalMode::Silent, ThermalMode::Cool, ThermalMode::Performance] {
                assert_eq!(apply_lever(&sbx, &ledger, m, Lever::GpuFan, None), StepStatus::AlreadyOriginal);
                assert_eq!(fan(), original);
            }
            assert_eq!(apply_lever(&sbx, &ledger, ThermalMode::Max, Lever::GpuFan, None), StepStatus::Applied);
            assert_eq!(fan(), Some(100));
            assert_eq!(apply_lever(&sbx, &ledger, ThermalMode::Cool, Lever::GpuFan, None), StepStatus::Applied);
            assert_eq!(fan(), original);
            apply_lever(&sbx, &ledger, ThermalMode::Max, Lever::GpuFan, None);
            restore_originals(&sbx, &ledger);
            assert_eq!(fan(), original);
            assert!(ledger.get_history().unwrap().iter().all(|e| e.rolled_back));
        }
        // No adjustable fan: said so, nothing recorded.
        let (sbx, ledger) = sbx_ledger();
        let st = apply_lever(&sbx, &ledger, ThermalMode::Max, Lever::GpuFan, None);
        assert!(matches!(st, StepStatus::Unsupported(_)));
        assert!(ledger.get_history().unwrap().is_empty());
    }

    #[test]
    fn heat_tweak_order() {
        let applied = vec!["a".to_string(), "b".to_string(), "c".to_string(), "d".to_string()];
        let heat = |id: &str| match id {
            "a" => 1,
            "b" => 3,
            "c" => 2,
            _ => 0,
        };
        assert_eq!(heat_tweaks_to_revert(ThermalMode::Silent, &applied, heat), vec!["b", "c", "a"]);
        assert_eq!(heat_tweaks_to_revert(ThermalMode::Cool, &applied, heat), vec!["b", "c"]);
        assert!(heat_tweaks_to_revert(ThermalMode::Max, &applied, heat).is_empty());
    }

    fn sbx_ledger() -> (crate::backend::SandboxEnv, StateLedger) {
        (crate::backend::SandboxEnv::new(), StateLedger::in_memory().unwrap())
    }

    #[test]
    fn silent_then_balanced_restores_exact_originals() {
        let (sbx, ledger) = sbx_ledger();
        let scheme = sbx.get_active_power_scheme().unwrap();
        for s in [PERFBOOSTMODE, PROCTHROTTLEMAX, PERFEPP, SYSCOOLPOL, parking::CPMINCORES] {
            sbx.write_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, s, Some(2), Some(1), false)
                .unwrap();
        }
        let before: Vec<_> = [PERFBOOSTMODE, PROCTHROTTLEMAX, PERFEPP, SYSCOOLPOL, parking::CPMINCORES]
            .iter()
            .map(|s| sbx.read_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, s).unwrap())
            .collect();
        let gpu_before = sbx.gpu_power_limits().unwrap().current_w;
        let overlay_before = sbx.get_power_overlay().unwrap();

        let steps = apply_levers(&sbx, &ledger, ThermalMode::Silent, true);
        assert!(steps.iter().all(|s| !matches!(s.status, StepStatus::Failed(_))), "{steps:?}");
        assert_eq!(
            sbx.read_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, PROCTHROTTLEMAX).unwrap(),
            (85, 85)
        );
        assert_eq!(sbx.gpu_power_limits().unwrap().current_w, 140.0);
        assert_eq!(sbx.get_power_overlay().unwrap(), OVERLAY_BEST_EFFICIENCY);

        // A second mode must not overwrite the recorded originals.
        apply_levers(&sbx, &ledger, ThermalMode::Max, true);
        assert_eq!(
            sbx.read_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, PERFEPP).unwrap(),
            (0, 0)
        );
        let open = ledger.get_history().unwrap().into_iter().filter(|e| !e.rolled_back).count();
        // 7 levers + the Class 1 parking variant (the sandbox CPU is hybrid), each recorded once.
        assert_eq!(open, 8, "one original per setting, recorded once");

        let restored = apply_levers(&sbx, &ledger, ThermalMode::Default, true);
        assert!(restored.iter().all(|s| s.status == StepStatus::Restored), "{restored:?}");
        let after: Vec<_> = [PERFBOOSTMODE, PROCTHROTTLEMAX, PERFEPP, SYSCOOLPOL, parking::CPMINCORES]
            .iter()
            .map(|s| sbx.read_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, s).unwrap())
            .collect();
        assert_eq!(before, after);
        assert_eq!(sbx.gpu_power_limits().unwrap().current_w, gpu_before);
        assert_eq!(sbx.get_power_overlay().unwrap(), overlay_before);
        // Nothing left to restore.
        assert_eq!(restore_originals(&sbx, &ledger)[0].status, StepStatus::AlreadyOriginal);
    }

    #[test]
    fn automatic_cycling_never_grows_the_ledger() {
        let (sbx, ledger) = sbx_ledger();
        let scheme = sbx.get_active_power_scheme().unwrap();
        let orig = sbx.read_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, parking::CPMINCORES).unwrap();
        apply_levers(&sbx, &ledger, ThermalMode::Cool, false);
        let rows = ledger.get_history().unwrap().len();
        assert!(rows > 0);
        let cycle = [ThermalMode::Balanced, ThermalMode::Performance, ThermalMode::Silent, ThermalMode::Default, ThermalMode::Max];
        for i in 0..50 {
            let steps = apply_levers(&sbx, &ledger, cycle[i % cycle.len()], false);
            assert!(steps.iter().all(|s| !matches!(s.status, StepStatus::Failed(_))), "{steps:?}");
        }
        assert_eq!(ledger.get_history().unwrap().len(), rows, "automatic switching must not add ledger rows");
        // Default chosen automatically writes the originals back but keeps them recorded.
        apply_levers(&sbx, &ledger, ThermalMode::Default, false);
        assert_eq!(sbx.read_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, parking::CPMINCORES).unwrap(), orig);
        assert!(ledger.get_history().unwrap().iter().all(|e| !e.rolled_back));
        // Manual restore closes them.
        restore_originals(&sbx, &ledger);
        assert!(ledger.get_history().unwrap().iter().all(|e| e.rolled_back));
    }

    #[test]
    fn class1_variants_recorded_when_present() {
        let (sbx, ledger) = sbx_ledger();
        let scheme = sbx.get_active_power_scheme().unwrap();
        sbx.write_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, PROCTHROTTLEMAX, Some(100), Some(100), false).unwrap();
        sbx.write_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, PROCTHROTTLEMAX1, Some(100), Some(100), false).unwrap();
        let st = apply_lever(&sbx, &ledger, ThermalMode::Silent, Lever::MaxState, Some(&scheme));
        assert_eq!(st, StepStatus::Applied);
        assert_eq!(sbx.read_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, PROCTHROTTLEMAX1).unwrap(), (85, 85));
        let steps = restore_originals(&sbx, &ledger);
        assert_eq!(steps.len(), 1, "class 1 folds into its lever: {steps:?}");
        assert_eq!(sbx.read_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, PROCTHROTTLEMAX1).unwrap(), (100, 100));
        // EPP1 absent in the sandbox: the lever still applies, the variant is skipped.
        sbx.write_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, PERFEPP, Some(50), Some(50), false).unwrap();
        assert_eq!(apply_lever(&sbx, &ledger, ThermalMode::Silent, Lever::Epp, Some(&scheme)), StepStatus::Applied);
    }

    #[test]
    fn overlay_skipped_off_balanced_and_vendor_unsupported_is_honest() {
        let (sbx, ledger) = sbx_ledger();
        let st = apply_lever(&sbx, &ledger, ThermalMode::Silent, Lever::PowerMode, Some("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"));
        assert!(matches!(st, StepStatus::Unsupported(_)));
        let st = apply_lever(&sbx, &ledger, ThermalMode::Silent, Lever::VendorFan, None);
        assert!(matches!(st, StepStatus::Unsupported(_)));
        assert!(ledger.get_history().unwrap().is_empty());
    }

    #[test]
    fn failed_write_is_reported_and_stays_undoable() {
        let (sbx, ledger) = sbx_ledger();
        let scheme = sbx.get_active_power_scheme().unwrap();
        sbx.write_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, PERFBOOSTMODE, Some(2), Some(2), false)
            .unwrap();
        sbx.state_write().inject_next_error = Some("denied".into());
        let st = apply_lever(&sbx, &ledger, ThermalMode::Silent, Lever::Boost, Some(&scheme));
        assert!(matches!(st, StepStatus::Failed(_)), "{st:?}");
        // The write may have changed one side before it failed, so the exact prior is kept
        // (committed) and undo restores it; restoring an unchanged value is harmless.
        assert_eq!(ledger.pending_count().unwrap(), 0);
        let open = open_entries(&ledger);
        assert_eq!(open.len(), 1, "{open:?}");
        restore_from_ledger(&sbx, &open[0].original_value).unwrap();
        assert_eq!(
            sbx.read_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, PERFBOOSTMODE).unwrap(),
            (2, 2)
        );
    }

    #[test]
    fn heat_guard_steps_down_when_hot_and_back_when_cool() {
        let mut g = HeatGuard::default();
        let m = ThermalMode::Max;
        // No sensor or a nonsense value: nothing happens.
        assert_eq!(g.evaluate(m, None, 1.0, 100.0), None);
        assert_eq!(g.evaluate(m, Some(17.0), 1.0, 100.0), None);
        assert_eq!(g.evaluate(m, Some(f32::NAN), 1.0, 100.0), None);
        // One hot second is a spike; two are heat.
        assert_eq!(g.evaluate(m, Some(93.0), 1.0, 100.0), None);
        assert_eq!(g.evaluate(m, Some(93.0), 1.0, 100.0), Some(ThermalMode::Performance));
        assert_eq!(g.base(), Some(ThermalMode::Max));
        // Still hot: the next step waits for STEP_S since the last switch.
        let cur = ThermalMode::Performance;
        assert_eq!(g.evaluate(cur, Some(92.0), 1.0, 1.0), None);
        assert_eq!(g.evaluate(cur, Some(92.0), 1.0, 2.0), None);
        assert_eq!(g.evaluate(cur, Some(92.0), 1.0, 6.0), Some(ThermalMode::Balanced));
        // Warm but not cool: holds.
        let cur = ThermalMode::Balanced;
        for _ in 0..60 {
            assert_eq!(g.evaluate(cur, Some(82.0), 1.0, 100.0), None);
        }
        // Cool for 30 s: one step back up per 30 s, ending at the user's mode.
        let mut cur = cur;
        let mut steps = Vec::new();
        for i in 0..200 {
            if let Some(n) = g.evaluate(cur, Some(60.0), 1.0, if i % 31 == 0 { 0.0 } else { 100.0 }) {
                steps.push(n);
                cur = n;
            }
        }
        assert_eq!(steps, vec![ThermalMode::Performance, ThermalMode::Max]);
        assert_eq!(g.base(), None);
    }

    #[test]
    fn heat_guard_steps_default_down_and_back() {
        let mut g = HeatGuard::default();
        let m = ThermalMode::Default;
        assert_eq!(g.evaluate(m, Some(93.0), 1.0, 100.0), None);
        assert_eq!(g.evaluate(m, Some(93.0), 1.0, 100.0), Some(ThermalMode::Performance));
        assert_eq!(g.base(), Some(ThermalMode::Default));
        let mut cur = ThermalMode::Performance;
        let mut steps = Vec::new();
        for i in 0..200 {
            if let Some(n) = g.evaluate(cur, Some(60.0), 1.0, if i % 31 == 0 { 0.0 } else { 100.0 }) {
                steps.push(n);
                cur = n;
            }
        }
        // Straight back to the user's Default, never through Max.
        assert_eq!(steps, vec![ThermalMode::Default]);
        assert_eq!(g.base(), None);
    }

    #[test]
    fn heat_guard_never_goes_below_silent_and_reset_forgets() {
        let mut g = HeatGuard::default();
        assert_eq!(g.evaluate(ThermalMode::Silent, Some(99.0), 3.0, 100.0), None);
        assert_eq!(g.evaluate(ThermalMode::Cool, Some(99.0), 3.0, 100.0), Some(ThermalMode::Silent));
        // A cold CPU (below the trusted range) still counts as cooled down.
        let mut cold = HeatGuard::default();
        assert_eq!(cold.evaluate(ThermalMode::Cool, Some(95.0), 3.0, 100.0), Some(ThermalMode::Silent));
        assert_eq!(cold.evaluate(ThermalMode::Silent, Some(24.0), 10.0, 100.0), None);
        assert_eq!(cold.evaluate(ThermalMode::Silent, Some(24.0), 10.0, 100.0), None);
        assert_eq!(cold.evaluate(ThermalMode::Silent, Some(24.0), 10.0, 100.0), Some(ThermalMode::Cool));
        g.reset();
        assert_eq!(g.base(), None);
        assert_eq!(g.evaluate(ThermalMode::Silent, Some(50.0), 60.0, 100.0), None);
    }

    #[test]
    fn lever_value_json_roundtrip() {
        let v = LeverValue::Power { scheme: "s".into(), setting: PERFEPP.into(), ac: 1, dc: 2 };
        assert_eq!(LeverValue::from_json(&v.to_json()), Some(v));
        assert!(LeverValue::from_json("garbage").is_none());
    }
}

#[cfg(test)]
mod hw_tests {
    use super::*;
    use crate::hardware::profile::{fixtures, FormFactor};

    #[test]
    fn every_profile_gets_rising_caps_above_base() {
        for (label, p) in fixtures::all() {
            let cap = |m| freq_cap_hw(m, &p, None);
            assert_eq!(cap(ThermalMode::Default), None, "{label}");
            let Some(base) = p.base_mhz else {
                assert_eq!(cap(ThermalMode::Cool), None, "{label}: no base clock, no cap");
                continue;
            };
            let (c, b, f) = (cap(ThermalMode::Cool).unwrap(), cap(ThermalMode::Balanced).unwrap(), cap(ThermalMode::Performance).unwrap());
            assert!(base < c && c < b && b < f, "{label}: {base} {c} {b} {f}");
            assert_eq!(cap(ThermalMode::Max), Some(0), "{label}");
        }
    }

    #[test]
    fn laptops_run_one_mode_cooler_on_battery() {
        for (label, p) in fixtures::all() {
            for m in [ThermalMode::Cool, ThermalMode::Balanced, ThermalMode::Performance, ThermalMode::Max] {
                let (ac, dc) = power_target_hw(Lever::Epp, m, &p, None).unwrap();
                if p.form == FormFactor::Laptop {
                    assert!(dc > ac, "{label} {m:?}: battery EPP {dc} should be more efficient than {ac}");
                } else {
                    assert_eq!(ac, dc, "{label} {m:?}");
                }
            }
            assert_eq!(power_target_hw(Lever::Epp, ThermalMode::Default, &p, None), None);
        }
    }

    #[test]
    fn calibration_used_only_on_the_same_processor() {
        let p = fixtures::all()[3].1.clone();
        let cal = FreqCalibration { cpu: p.brand.clone(), base_mhz: 3800, cool: 4300, balanced: 4500, performance: 4700 };
        assert_eq!(freq_cap_hw(ThermalMode::Balanced, &p, Some(&cal)), Some(4500));
        assert_eq!(freq_cap_hw(ThermalMode::Max, &p, Some(&cal)), Some(0));
        let other = FreqCalibration { cpu: "AMD Ryzen 7 7700X".into(), ..cal.clone() };
        assert_eq!(freq_cap_hw(ThermalMode::Balanced, &p, Some(&other)), freq_cap_mhz(ThermalMode::Balanced, Some(3800)));
        let broken = FreqCalibration { balanced: 4800, ..cal };
        assert!(!broken.fits(&p));
    }
}

#[cfg(test)]
mod capability_tests {
    use super::*;
    use crate::hardware::profile::{fixtures, FormFactor};

    #[test]
    fn capabilities_follow_the_hardware() {
        let sbx = crate::backend::SandboxEnv::new();
        for (label, p) in fixtures::all() {
            let caps = capabilities(&sbx, &p);
            assert_eq!(caps.len(), Lever::ALL.len(), "{label}");
            let cap = |l: Lever| caps.iter().find(|c| c.0 == l).unwrap().1;
            if p.form == FormFactor::VirtualMachine {
                assert_eq!(cap(Lever::Boost), Capability::NoEffect("CapVirtualMachine"), "{label}");
            }
            if p.base_mhz.is_none() {
                assert_eq!(cap(Lever::FreqCap), Capability::Unsupported("CapNoBaseClock"), "{label}");
            }
            for (_, c) in &caps {
                assert!(c.reason().is_none_or(|r| r.starts_with("Cap")), "{label}: {c:?}");
            }
        }
        let arm = crate::hardware::profile::HwProfile { x86: false, ..fixtures::all()[3].1.clone() };
        assert_eq!(lever_capability(&sbx, Lever::Epp, &arm), Capability::Unsupported("CapNotX86"));
    }
}
