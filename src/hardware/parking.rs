//! CPU Core Parking Detection & Tuning Engine.
//!
//! Provides inspection of Windows power scheme core parking thresholds
//! (`CPMINCORES`, `CPMAXCORES`, and Class 1 P-core `CPMINCORES1`/`CPMAXCORES1`),
//! live logical processor status visualization via NT/PDH telemetry,
//! and atomic unparking/snapshot rollback via `powrprof.dll`.

use serde::{Deserialize, Serialize};

use crate::core::backend::is_unsupported_power_guid_error;
use crate::core::error::{Result, WinBlastError};
use crate::hardware::monitor;
use crate::hardware::power;

pub const SUB_PROCESSOR: &str = "54533251-82be-4824-96c1-47b60b740d00";
pub const CPMINCORES: &str = "0cc5b647-c1df-4637-891a-dec35c318583";
pub const CPMAXCORES: &str = "ea062031-0e34-4ff1-9b6d-eb1059334028";
pub const CPMINCORES1: &str = "0cc5b647-c1df-4637-891a-dec35c318584";
pub const CPMAXCORES1: &str = "ea062031-0e34-4ff1-9b6d-eb1059334029";

/// Status of an individual logical CPU core.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreStatus {
    pub core_index: usize,
    /// Only meaningful when the state's parking was measured
    /// ([`CoreParkingState::parking_measured`]).
    pub is_parked: bool,
    /// Utilization in percent; [`USAGE_NOT_MEASURED`] when no sampling interval was taken.
    /// Read through [`CoreStatus::measured_usage`].
    pub usage_pct: f32,
    pub core_type_label: String, // e.g. "P-Core", "E-Core", or "Core"
}

/// `usage_pct` of a core whose utilization was not measured (shown as "—", never as 0 %).
/// Negative rather than NaN so the row still round-trips through JSON.
pub const USAGE_NOT_MEASURED: f32 = -1.0;

impl CoreStatus {
    /// Measured utilization, or `None` when it was not measured.
    pub fn measured_usage(&self) -> Option<f32> {
        (self.usage_pct.is_finite() && self.usage_pct >= 0.0).then(|| self.usage_pct.min(100.0))
    }
}

/// Build per-core rows from one live sample. Usage that was not measured is marked
/// [`USAGE_NOT_MEASURED`] instead of 0 %. Parking flags apply only when every core has one
/// (otherwise all stay unmeasured). Returns the rows and, when parking was measured, the
/// `(unparked, parked)` counts.
pub(crate) fn build_core_statuses(
    total_cores: usize,
    usages: Option<&[f32]>,
    parked: Option<&[bool]>,
    label: impl Fn(usize) -> String,
) -> (Vec<CoreStatus>, Option<(usize, usize)>) {
    let parked = parked.filter(|p| p.len() >= total_cores);
    let cores: Vec<CoreStatus> = (0..total_cores)
        .map(|i| CoreStatus {
            core_index: i,
            is_parked: parked.and_then(|p| p.get(i).copied()).unwrap_or(false),
            usage_pct: usages
                .and_then(|u| u.get(i).copied())
                .filter(|u| u.is_finite())
                .map_or(USAGE_NOT_MEASURED, |u| u.clamp(0.0, 100.0)),
            core_type_label: label(i),
        })
        .collect();
    let counts = parked.map(|_| parking_counts(&cores));
    (cores, counts)
}

/// `(unparked, parked)` over all rows.
fn parking_counts(cores: &[CoreStatus]) -> (usize, usize) {
    let parked = cores.iter().filter(|c| c.is_parked).count();
    (cores.len() - parked, parked)
}

/// Global CPU Core Parking overview.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoreParkingState {
    pub total_cores: usize,
    pub unparked_count: usize,
    pub parked_count: usize,
    pub min_cores_ac_pct: u32,
    pub min_cores_dc_pct: u32,
    pub max_cores_ac_pct: u32,
    pub is_fully_unparked: bool,
    pub is_hybrid_architecture: bool,
    pub cores: Vec<CoreStatus>,
    #[serde(default)]
    pub on_ac_power: bool,
    #[serde(default)]
    pub max_cores_dc_pct: u32,
    #[serde(default)]
    pub pcore_min_ac_pct: Option<u32>,
    #[serde(default)]
    pub pcore_min_dc_pct: Option<u32>,
    #[serde(default)]
    pub pcore_max_ac_pct: Option<u32>,
    #[serde(default)]
    pub pcore_max_dc_pct: Option<u32>,
    /// False when the active plan's parking thresholds could not be read: the numbers above are
    /// then unknown (shown as "—"), never assumed.
    #[serde(default)]
    pub thresholds_known: bool,
}

/// Exact serializable snapshot of all active power scheme core parking thresholds
/// for lossless `StateLedger` rollback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParkingSnapshot {
    /// Power scheme GUID the thresholds were read from. Rollback writes back into this scheme
    /// (not whichever plan happens to be active later). `None` for legacy ledger rows = active plan.
    #[serde(default)]
    pub scheme: Option<String>,
    pub min_ac: u32,
    pub min_dc: u32,
    pub max_ac: u32,
    pub max_dc: u32,
    pub min1: Option<(u32, u32)>,
    pub max1: Option<(u32, u32)>,
}

impl ParkingSnapshot {
    /// Serialize this snapshot into JSON for ledger storage.
    pub fn serialize(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| {
            format!(
                "{{\"min_ac\":{},\"min_dc\":{},\"max_ac\":{},\"max_dc\":{},\"min1\":null,\"max1\":null}}",
                self.min_ac, self.min_dc, self.max_ac, self.max_dc
            )
        })
    }

    /// Deserialize a previously stored JSON snapshot (returning `None` for legacy strings).
    pub fn deserialize(raw: &str) -> Option<Self> {
        serde_json::from_str::<Self>(raw.trim()).ok()
    }
}

/// Evaluate whether the active power rail (`AC` when `on_ac`, `DC` otherwise) keeps all
/// cores unparked (`min >= 100 && max >= 100`), including Class 1 P-core bounds on hybrid CPUs.
#[allow(clippy::too_many_arguments)]
pub(crate) fn compute_is_fully_unparked(
    on_ac: bool,
    is_hybrid: bool,
    min_ac: u32,
    min_dc: u32,
    max_ac: u32,
    max_dc: u32,
    min1: Option<(u32, u32)>,
    max1: Option<(u32, u32)>,
) -> bool {
    let (active_min, active_max) = if on_ac {
        (min_ac, max_ac)
    } else {
        (min_dc, max_dc)
    };
    if active_min < 100 || active_max < 100 {
        return false;
    }
    if is_hybrid {
        if let Some((ac1, dc1)) = min1 {
            if (if on_ac { ac1 } else { dc1 }) < 100 {
                return false;
            }
        }
        if let Some((ac1, dc1)) = max1 {
            if (if on_ac { ac1 } else { dc1 }) < 100 {
                return false;
            }
        }
    }
    true
}

impl CoreParkingState {
    /// True when the per-core parked flags come from the kernel's live Parking Status. When
    /// false, both counts are 0 and the flags are unknown (shown as "—"), not "unparked".
    pub fn parking_measured(&self) -> bool {
        !self.cores.is_empty() && self.unparked_count + self.parked_count > 0
    }

    /// Measured parked flag of one core, or `None` when parking was not measured.
    pub fn measured_parked(&self, core: usize) -> Option<bool> {
        self.parking_measured()
            .then(|| self.cores.get(core).map(|c| c.is_parked))
            .flatten()
    }

    /// Merge one live metrics tick into the per-core rows. Only measured values are applied:
    /// an unwarmed CPU sample leaves usage untouched, and a tick without parking flags for
    /// every core leaves the parked flags and counts untouched. The plan's thresholds never
    /// override a measured parked flag.
    pub fn apply_live_metrics(&mut self, m: &monitor::SystemMetrics) {
        if self.cores.is_empty() {
            return;
        }
        for (i, core) in self.cores.iter_mut().enumerate() {
            if let Some(usage) = m.measured_core_usage(i) {
                core.usage_pct = usage;
            }
        }
        if m.core_parked.len() >= self.cores.len() {
            for (core, &parked) in self.cores.iter_mut().zip(&m.core_parked) {
                core.is_parked = parked;
            }
            (self.unparked_count, self.parked_count) = parking_counts(&self.cores);
        }
    }

    /// Detect the current core parking configuration and live kernel parking statuses
    /// without sleeping (safe for UI startup and unit tests).
    pub fn detect() -> Self {
        Self::detect_internal(false)
    }

    /// Detect core parking state on a background worker, performing a single ~100ms
    /// NT/PDH sample so per-core CPU utilization and parking states are measured live.
    pub fn detect_sampled() -> Self {
        Self::detect_internal(true)
    }

    fn detect_internal(sample_usage: bool) -> Self {
        let on_ac = power::is_on_ac_power();
        let min = power::read_power_setting_index(None, SUB_PROCESSOR, CPMINCORES).ok();
        let max = power::read_power_setting_index(None, SUB_PROCESSOR, CPMAXCORES).ok();
        let thresholds_known = min.is_some() && max.is_some();
        // Unknown thresholds stay 0 and are flagged; nothing is assumed about them.
        let (min_ac, min_dc) = min.unwrap_or((0, 0));
        let (max_ac, max_dc) = max.unwrap_or((0, 0));
        let min1 = power::read_power_setting_index(None, SUB_PROCESSOR, CPMINCORES1).ok();
        let max1 = power::read_power_setting_index(None, SUB_PROCESSOR, CPMAXCORES1).ok();

        let live = monitor::sample_live_cpu_and_parking(sample_usage);
        let total_cores = live
            .core_count
            .max(live.core_usages.as_ref().map_or(0, Vec::len))
            .max(live.core_parked.as_ref().map_or(0, Vec::len))
            .max(1);

        // Use true hardware EfficiencyClass from Win32 GetLogicalProcessorInformationEx
        let topo = crate::hardware::cpu::query_win32_core_topology(total_cores);
        let is_hybrid = topo.as_ref().is_some_and(|t| t.has_hybrid);

        let is_fully_unparked = thresholds_known
            && compute_is_fully_unparked(on_ac, is_hybrid, min_ac, min_dc, max_ac, max_dc, min1, max1);

        let (cores, counts) = build_core_statuses(
            total_cores,
            live.core_usages.as_deref(),
            live.core_parked.as_deref(),
            |i| {
                topo.as_ref()
                    .and_then(|t| t.logical_core_types.get(i).copied())
                    .unwrap_or("Core")
                    .to_string()
            },
        );
        // Unmeasured parking leaves both counts at 0, which `parking_measured()` reports and the
        // view shows as "—".
        let (unparked_count, parked_count) = counts.unwrap_or((0, 0));

        Self {
            total_cores,
            unparked_count,
            parked_count,
            min_cores_ac_pct: min_ac,
            min_cores_dc_pct: min_dc,
            max_cores_ac_pct: max_ac,
            is_fully_unparked,
            is_hybrid_architecture: is_hybrid,
            cores,
            on_ac_power: on_ac,
            max_cores_dc_pct: max_dc,
            pcore_min_ac_pct: min1.map(|(ac, _)| ac),
            pcore_min_dc_pct: min1.map(|(_, dc)| dc),
            pcore_max_ac_pct: max1.map(|(ac, _)| ac),
            pcore_max_dc_pct: max1.map(|(_, dc)| dc),
            thresholds_known,
        }
    }
}

/// Capture the active scheme's core parking thresholds (`CPMINCORES`, `CPMAXCORES`, optional
/// Class 1) together with the scheme GUID. Fails closed: if the primary thresholds cannot be read,
/// no snapshot is produced, so a change is never recorded against an invented "previous" value.
pub fn capture_parking_snapshot() -> Result<ParkingSnapshot> {
    let scheme = power::get_active_power_scheme()?;
    let read_scheme = scheme.clone();
    capture_parking_snapshot_exact_with(Some(scheme), |guid| {
        power::read_power_setting_exact(Some(&read_scheme), SUB_PROCESSOR, guid)
    })
}

/// Backend-agnostic snapshot capture: `read` returns the (AC, DC) index of one parking setting.
/// Both sides come from a backend that reads them together; prefer
/// [`capture_parking_snapshot_exact_with`] where per-side reads are available.
pub fn capture_parking_snapshot_with(
    scheme: Option<String>,
    read: impl Fn(&str) -> Result<(u32, u32)>,
) -> Result<ParkingSnapshot> {
    capture_parking_snapshot_exact_with(scheme, |guid| read(guid).map(|(ac, dc)| (Some(ac), Some(dc))))
}

/// Snapshot capture from exact per-side reads. A side that cannot be read is never filled from
/// the other side: the primary thresholds then fail the capture, and a Class 1 setting with an
/// unreadable side fails it too (it would be changed but could not be put back). A Class 1
/// setting that cannot be read at all is left out (not changed, not restored).
pub fn capture_parking_snapshot_exact_with(
    scheme: Option<String>,
    read: impl Fn(&str) -> Result<(Option<u32>, Option<u32>)>,
) -> Result<ParkingSnapshot> {
    let both = |guid: &str| -> Result<(u32, u32)> {
        match read(guid)? {
            (Some(ac), Some(dc)) => Ok((ac, dc)),
            _ => Err(unreadable_side_error(guid)),
        }
    };
    let (min_ac, min_dc) = both(CPMINCORES)?;
    let (max_ac, max_dc) = both(CPMAXCORES)?;
    let class1 = |guid: &str| -> Result<Option<(u32, u32)>> {
        match read(guid) {
            Ok((Some(ac), Some(dc))) => Ok(Some((ac, dc))),
            Ok(_) => Err(unreadable_side_error(guid)),
            Err(_) => Ok(None),
        }
    };
    Ok(ParkingSnapshot {
        scheme,
        min_ac,
        min_dc,
        max_ac,
        max_dc,
        min1: class1(CPMINCORES1)?,
        max1: class1(CPMAXCORES1)?,
    })
}

fn unreadable_side_error(guid: &str) -> WinBlastError {
    WinBlastError::Hardware(format!(
        "Core parking setting {guid}: the plugged-in or on-battery value could not be read, so nothing was changed"
    ))
}

/// Windows Balanced plan GUID (source of the stock parking thresholds).
pub const BALANCED_SCHEME: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

/// Stock thresholds used only by the sandbox backend, which has no factory-default table.
/// The real restore path ([`try_stock_parking_snapshot_with`]) never uses it.
pub const FALLBACK_STOCK: (u32, u32) = (10, 5);

/// Build the "Windows default parking" snapshot from the Balanced plan's factory defaults
/// (`read_default` → `PowerReadAC/DCDefaultIndex`). Fails when the default `CPMINCORES` cannot
/// be read or is out of range (> 100 %): no substitute value is written. A Class 1 default that
/// cannot be read leaves Class 1 untouched; an out-of-range one fails.
/// Max cores always 100% (Windows never caps max cores by default).
pub fn try_stock_parking_snapshot_with(
    target_scheme: Option<String>,
    read_default: impl Fn(&str) -> Option<(u32, u32)>,
) -> Result<ParkingSnapshot> {
    let in_range = |(ac, dc): (u32, u32)| ac <= 100 && dc <= 100;
    let out_of_range = |guid: &str, (ac, dc): (u32, u32)| {
        WinBlastError::Hardware(format!(
            "Windows' default core parking value for {guid} is out of range ({ac}/{dc}), so nothing was changed"
        ))
    };
    let min = read_default(CPMINCORES).ok_or_else(|| {
        WinBlastError::Hardware(
            "Windows' default core parking values could not be read, so nothing was changed".into(),
        )
    })?;
    if !in_range(min) {
        return Err(out_of_range(CPMINCORES, min));
    }
    let min1 = match read_default(CPMINCORES1) {
        Some(v) if in_range(v) => Some(v),
        Some(v) => return Err(out_of_range(CPMINCORES1, v)),
        None => None,
    };
    Ok(ParkingSnapshot {
        scheme: target_scheme,
        min_ac: min.0,
        min_dc: min.1,
        max_ac: 100,
        max_dc: 100,
        min1,
        max1: Some((100, 100)),
    })
}

/// Sandbox variant of [`try_stock_parking_snapshot_with`] that falls back to [`FALLBACK_STOCK`].
/// Not used on a real system.
pub fn stock_parking_snapshot_with(
    target_scheme: Option<String>,
    read_default: impl Fn(&str) -> Option<(u32, u32)>,
) -> ParkingSnapshot {
    let min = read_default(CPMINCORES)
        .filter(|(ac, dc)| *ac <= 100 && *dc <= 100)
        .unwrap_or(FALLBACK_STOCK);
    let min1 = read_default(CPMINCORES1)
        .filter(|(ac, dc)| *ac <= 100 && *dc <= 100)
        .unwrap_or(min);
    ParkingSnapshot {
        scheme: target_scheme,
        min_ac: min.0,
        min_dc: min.1,
        max_ac: 100,
        max_dc: 100,
        min1: Some(min1),
        max1: Some((100, 100)),
    }
}

fn write_parking_thresholds(snap: &ParkingSnapshot, unhide: bool) -> Result<()> {
    let scheme = snap.scheme.as_deref();
    write_parking_thresholds_with(
        snap,
        // Exact per-side priors: a side that cannot be read is not filled from the other one.
        |guid| match power::read_power_setting_exact(scheme, SUB_PROCESSOR, guid)? {
            (Some(ac), Some(dc)) => Ok((ac, dc)),
            _ => Err(unreadable_side_error(guid)),
        },
        |guid, ac, dc, unhide_attr| {
            power::write_power_setting_index(scheme, SUB_PROCESSOR, guid, Some(ac), Some(dc), unhide_attr)
        },
        unhide,
    )
}

/// Write all parking thresholds as one unit. The four settings' prior values are read first; if
/// any write fails (a Class 1 setting that does not exist is skipped, not a failure), every
/// setting already written is put back, so the system never stays half-changed without an
/// Undo entry.
pub(crate) fn write_parking_thresholds_with(
    snap: &ParkingSnapshot,
    read: impl Fn(&str) -> Result<(u32, u32)>,
    write: impl Fn(&str, u32, u32, bool) -> Result<()>,
    unhide: bool,
) -> Result<()> {
    // (setting, target AC/DC, required)
    type Step<'a> = (&'a str, Option<(u32, u32)>, bool);
    let plan: [Step; 4] = [
        (CPMINCORES, Some((snap.min_ac, snap.min_dc)), true),
        (CPMAXCORES, Some((snap.max_ac, snap.max_dc)), true),
        (CPMINCORES1, snap.min1, false),
        (CPMAXCORES1, snap.max1, false),
    ];
    let mut written: Vec<(&str, (u32, u32))> = Vec::new();
    let rollback = |written: &[(&str, (u32, u32))]| {
        for (guid, (ac, dc)) in written.iter().rev() {
            if let Err(e) = write(guid, *ac, *dc, false) {
                tracing::warn!("could not put core parking setting {guid} back: {e}");
            }
        }
    };
    for (guid, target, required) in plan {
        let Some((ac, dc)) = target else { continue };
        let prior = match read(guid) {
            Ok(p) => p,
            Err(e) if !required && is_unsupported_power_guid_error(&e) => continue,
            Err(e) => {
                rollback(&written);
                return Err(e);
            }
        };
        if let Err(e) = write(guid, ac, dc, unhide) {
            if !required && is_unsupported_power_guid_error(&e) {
                continue;
            }
            tracing::warn!("core parking setting {guid} failed: {e}");
            rollback(&written);
            return Err(e);
        }
        written.push((guid, prior));
    }
    Ok(())
}

/// Apply an exact [`ParkingSnapshot`] back to the active Windows power scheme.
pub fn apply_parking_snapshot(snap: &ParkingSnapshot) -> Result<()> {
    write_parking_thresholds(snap, false)?;
    tracing::info!(
        "Applied core parking snapshot (min={}/{}, max={}/{})",
        snap.min_ac,
        snap.min_dc,
        snap.max_ac,
        snap.max_dc
    );
    Ok(())
}

/// Unpark all CPU cores: sets `CPMINCORES`/`CPMAXCORES` (and Class 1 `CPMINCORES1`/`CPMAXCORES1`
/// if supported) to 100% across AC and DC profiles natively via `powrprof.dll`, unhides Core Parking
/// in Power Options GUI, and rolls back `CPMINCORES` if `CPMAXCORES` fails.
pub fn unpark_all_cores() -> Result<()> {
    let snap = ParkingSnapshot {
        scheme: power::get_active_power_scheme().ok(),
        min_ac: 100,
        min_dc: 100,
        max_ac: 100,
        max_dc: 100,
        min1: Some((100, 100)),
        max1: Some((100, 100)),
    };
    write_parking_thresholds(&snap, true)?;
    tracing::info!("All CPU logical cores successfully unparked (100% min/max AC & DC)");
    Ok(())
}

/// Restore Windows' default core parking on the *active* plan: the Balanced plan's factory
/// `CPMINCORES` (read via `PowerReadAC/DCDefaultIndex`), `CPMAXCORES` 100%. This lets Windows
/// park idle cores again even when the active plan is a performance plan whose own default is 100%.
pub fn restore_stock_parking() -> Result<()> {
    let active = power::get_active_power_scheme().ok();
    // Windows' own default must be readable and in range: no invented "stock" value is written.
    power::read_power_setting_default(BALANCED_SCHEME, SUB_PROCESSOR, CPMINCORES).map_err(|e| {
        WinBlastError::Hardware(format!(
            "Windows' default core parking values could not be read, so nothing was changed ({e})"
        ))
    })?;
    let snap = try_stock_parking_snapshot_with(active, |guid| {
        power::read_power_setting_default(BALANCED_SCHEME, SUB_PROCESSOR, guid).ok()
    })?;
    write_parking_thresholds(&snap, false)?;
    tracing::info!("Stock Windows CPU core parking thresholds restored");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_core_parking_detect() {
        let t0 = std::time::Instant::now();
        let state = CoreParkingState::detect();
        assert!(
            t0.elapsed() < std::time::Duration::from_secs(15),
            "detect took too long: {:?}",
            t0.elapsed()
        );
        assert!(state.total_cores >= 1);
        assert_eq!(state.cores.len(), state.total_cores);
        if state.parking_measured() {
            assert_eq!(state.unparked_count + state.parked_count, state.total_cores);
        } else {
            assert_eq!(state.unparked_count + state.parked_count, 0);
            assert_eq!(state.measured_parked(0), None);
        }
        // `detect()` takes no sampling interval: usage is never presented as measured.
        assert!(state.cores.iter().all(|c| c.measured_usage().is_none()));
        for c in &state.cores {
            assert!(
                matches!(c.core_type_label.as_str(), "Core" | "P-Core" | "E-Core"),
                "Unexpected core_type_label: {:?}",
                c.core_type_label
            );
        }
    }

    #[test]
    fn failed_pcore_write_puts_main_thresholds_back() {
        use std::cell::RefCell;
        use std::collections::HashMap;
        let store: RefCell<HashMap<String, (u32, u32)>> = RefCell::new(
            [(CPMINCORES, (5, 5)), (CPMAXCORES, (100, 100)), (CPMINCORES1, (5, 5)), (CPMAXCORES1, (100, 100))]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
        );
        let read = |g: &str| {
            store.borrow().get(g).copied().ok_or_else(|| crate::core::error::WinBlastError::Hardware("absent".into()))
        };
        let write = |g: &str, ac: u32, dc: u32, _u: bool| {
            if g == CPMINCORES1 && ac == 100 {
                return Err(crate::core::error::WinBlastError::Hardware("access denied".into()));
            }
            store.borrow_mut().insert(g.to_string(), (ac, dc));
            Ok(())
        };
        let unpark = ParkingSnapshot {
            scheme: None,
            min_ac: 100,
            min_dc: 100,
            max_ac: 100,
            max_dc: 100,
            min1: Some((100, 100)),
            max1: Some((100, 100)),
        };
        assert!(write_parking_thresholds_with(&unpark, read, write, true).is_err());
        let s = store.borrow();
        assert_eq!(s[CPMINCORES], (5, 5), "main threshold must be put back");
        assert_eq!(s[CPMAXCORES], (100, 100));
        assert_eq!(s[CPMINCORES1], (5, 5));
    }

    #[test]
    fn test_parking_snapshot_roundtrip_and_active_rail_logic() {
        let snap = ParkingSnapshot {
            scheme: Some("381b4222-f694-41f0-9685-ff5bb260df2e".to_string()),
            min_ac: 0,
            min_dc: 100,
            max_ac: 100,
            max_dc: 100,
            min1: Some((50, 10)),
            max1: Some((100, 100)),
        };
        let encoded = snap.serialize();
        let decoded = ParkingSnapshot::deserialize(&encoded).expect("Snapshot must deserialize");
        assert_eq!(decoded, snap);
        assert!(ParkingSnapshot::deserialize("unparked").is_none());
        assert!(ParkingSnapshot::deserialize("parked").is_none());

        // On AC when min_ac=0 and min_dc=100 -> must NOT be considered unparked!
        assert!(!compute_is_fully_unparked(
            true, false, 0, 100, 100, 100, None, None
        ));
        // On DC when min_ac=100 and min_dc=5 -> must NOT be considered unparked!
        assert!(!compute_is_fully_unparked(
            false, false, 100, 5, 100, 100, None, None
        ));
        // When max_ac < 100 -> must NOT be considered unparked!
        assert!(!compute_is_fully_unparked(
            true, false, 100, 100, 50, 100, None, None
        ));
        // Hybrid CPU with Class 1 min1 < 100 -> must NOT be considered unparked!
        assert!(!compute_is_fully_unparked(
            true,
            true,
            100,
            100,
            100,
            100,
            Some((50, 100)),
            Some((100, 100))
        ));
        // Hybrid CPU with all active-rail min/max >= 100 -> unparked!
        assert!(compute_is_fully_unparked(
            true,
            true,
            100,
            5,
            100,
            100,
            Some((100, 5)),
            Some((100, 100))
        ));
    }

    #[test]
    fn unmeasured_cores_are_flagged_not_zeroed() {
        let label = |_| "Core".to_string();
        let (none, counts) = build_core_statuses(2, None, None, label);
        assert!(none.iter().all(|c| c.measured_usage().is_none()));
        assert_eq!(counts, None);

        let (live, counts) =
            build_core_statuses(3, Some(&[10.0, f32::NAN, 250.0]), Some(&[true, false, false]), label);
        assert_eq!(live[0].measured_usage(), Some(10.0));
        assert_eq!(live[1].measured_usage(), None, "NaN is not a measurement");
        assert_eq!(live[2].measured_usage(), Some(100.0));
        assert!(live[0].is_parked);
        assert_eq!(counts, Some((2, 1)));

        // Parking flags for only some cores: none of them count as measured.
        let (short, counts) = build_core_statuses(2, None, Some(&[true]), label);
        assert_eq!(counts, None);
        assert!(!short[0].is_parked);

        // The sentinel survives a JSON round trip (NaN would not).
        let json = serde_json::to_string(&none[0]).unwrap();
        let back: CoreStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(back.measured_usage(), None);
    }

    #[test]
    fn snapshot_never_mirrors_an_unreadable_side() {
        type Side = (Option<u32>, Option<u32>);
        // `min1 == None`: the Class 1 setting cannot be read at all.
        let reader = |min: Side, min1: Option<Side>| {
            move |g: &str| -> Result<Side> {
                match (g, min1) {
                    (CPMINCORES, _) => Ok(min),
                    (CPMAXCORES, _) => Ok((Some(100), Some(100))),
                    (CPMINCORES1, Some(v)) => Ok(v),
                    _ => Err(WinBlastError::Hardware("absent".into())),
                }
            }
        };
        // Both sides readable: exact values, absent Class 1 left out.
        let ok = capture_parking_snapshot_exact_with(None, reader((Some(5), Some(10)), Some((Some(7), Some(8))))).unwrap();
        assert_eq!((ok.min_ac, ok.min_dc, ok.min1, ok.max1), (5, 10, Some((7, 8)), None));
        // DC unreadable on a primary threshold: no snapshot, never (5, 5).
        assert!(capture_parking_snapshot_exact_with(None, reader((Some(5), None), Some((Some(7), Some(8))))).is_err());
        assert!(capture_parking_snapshot_exact_with(None, reader((None, Some(5)), Some((Some(7), Some(8))))).is_err());
        // Class 1 present but one side unreadable: fail closed rather than mirror.
        assert!(capture_parking_snapshot_exact_with(None, reader((Some(5), Some(10)), Some((Some(7), None)))).is_err());
        // Class 1 not readable at all: left out.
        let no1 = capture_parking_snapshot_exact_with(
            None,
            reader((Some(5), Some(10)), None),
        )
        .unwrap();
        assert_eq!(no1.min1, None);
    }

    #[test]
    fn stock_snapshot_refuses_unreadable_or_out_of_range_defaults() {
        let ok = try_stock_parking_snapshot_with(Some("x".into()), |g| match g {
            CPMINCORES => Some((10, 5)),
            CPMINCORES1 => Some((0, 0)),
            _ => None,
        })
        .unwrap();
        assert_eq!((ok.min_ac, ok.min_dc, ok.min1), (10, 5, Some((0, 0))));
        assert!(try_stock_parking_snapshot_with(None, |_| None).is_err());
        assert!(try_stock_parking_snapshot_with(None, |_| Some((500, 500))).is_err());
        assert!(try_stock_parking_snapshot_with(None, |g| match g {
            CPMINCORES => Some((10, 5)),
            _ => Some((101, 0)),
        })
        .is_err());
        // Class 1 default unreadable: Class 1 is left alone, not copied from CPMINCORES.
        let no1 = try_stock_parking_snapshot_with(None, |g| (g == CPMINCORES).then_some((10, 5))).unwrap();
        assert_eq!(no1.min1, None);
    }

    #[test]
    fn live_metrics_merge_applies_only_measured_values() {
        let metrics = |usages: Vec<f32>, parked: Vec<bool>| monitor::SystemMetrics {
            cpu_usage: 50.0,
            core_usages: usages,
            core_parked: parked,
            total_ram_mb: 1,
            used_ram_mb: 1,
            available_ram_mb: 0,
            ram_percentage: 100.0,
            process_count: 0,
            thread_count: 0,
            timer_resolution_ns: 1,
            timestamp: chrono::Utc::now(),
        };
        let (cores, _) = build_core_statuses(2, None, None, |_| "Core".to_string());
        let mut state = CoreParkingState {
            total_cores: 2,
            // Policy says "fully unparked" (e.g. stale after an AC/DC switch) ...
            is_fully_unparked: true,
            cores,
            ..Default::default()
        };
        // Unwarmed, parking not measured: nothing becomes "measured".
        state.apply_live_metrics(&metrics(Vec::new(), Vec::new()));
        assert!(state.cores.iter().all(|c| c.measured_usage().is_none()));
        assert!(!state.parking_measured());
        assert_eq!(state.measured_parked(1), None);

        // ... but the kernel reports core 1 parked: the measurement wins.
        state.apply_live_metrics(&metrics(vec![40.0, 60.0], vec![false, true]));
        assert!(state.parking_measured());
        assert_eq!(state.measured_parked(1), Some(true));
        assert_eq!(state.cores[0].measured_usage(), Some(40.0));
        assert_eq!((state.unparked_count, state.parked_count), (1, 1));

        // A later tick without a full parking measurement keeps the last measured flags.
        state.apply_live_metrics(&metrics(vec![40.0, 60.0], vec![false]));
        assert_eq!(state.measured_parked(1), Some(true));
        assert_eq!((state.unparked_count, state.parked_count), (1, 1));
    }
}
