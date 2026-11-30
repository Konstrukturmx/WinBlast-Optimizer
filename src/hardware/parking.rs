//! CPU Core Parking Detection & Tuning Engine.
//!
//! Provides inspection of Windows power scheme core parking thresholds
//! (`CPMINCORES`, `CPMAXCORES`, and Class 1 P-core `CPMINCORES1`/`CPMAXCORES1`),
//! live logical processor status visualization via NT/PDH telemetry,
//! and atomic unparking/snapshot rollback via `powrprof.dll`.

use serde::{Deserialize, Serialize};

use crate::core::backend::is_unsupported_power_guid_error;
use crate::core::error::Result;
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
    pub is_parked: bool,
    pub usage_pct: f32,
    pub core_type_label: String, // e.g. "P-Core", "E-Core", or "Core"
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

        let (core_usages, core_parked) = monitor::sample_live_cpu_and_parking(sample_usage);
        let total_cores = core_usages.len().max(core_parked.len()).max(1);

        // Use true hardware EfficiencyClass from Win32 GetLogicalProcessorInformationEx
        let topo = crate::hardware::cpu::query_win32_core_topology(total_cores);
        let is_hybrid = topo.as_ref().is_some_and(|t| t.has_hybrid);

        let is_fully_unparked = thresholds_known
            && compute_is_fully_unparked(on_ac, is_hybrid, min_ac, min_dc, max_ac, max_dc, min1, max1);

        let mut cores = Vec::with_capacity(total_cores);
        let mut unparked_count = 0usize;
        let mut parked_count = 0usize;

        for i in 0..total_cores {
            let raw_usage = core_usages.get(i).copied().unwrap_or(0.0);
            let usage = if raw_usage.is_finite() {
                raw_usage.clamp(0.0, 100.0)
            } else {
                0.0
            };
            let is_parked = core_parked.get(i).copied().unwrap_or(false);

            if is_parked {
                parked_count += 1;
            } else {
                unparked_count += 1;
            }

            let core_type_label = topo
                .as_ref()
                .and_then(|t| t.logical_core_types.get(i).copied())
                .unwrap_or("Core")
                .to_string();

            cores.push(CoreStatus {
                core_index: i,
                is_parked,
                usage_pct: usage,
                core_type_label,
            });
        }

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
    capture_parking_snapshot_with(Some(scheme), |guid| {
        power::read_power_setting_index(Some(&read_scheme), SUB_PROCESSOR, guid)
    })
}

/// Backend-agnostic snapshot capture: `read` returns the (AC, DC) index of one parking setting.
pub fn capture_parking_snapshot_with(
    scheme: Option<String>,
    read: impl Fn(&str) -> Result<(u32, u32)>,
) -> Result<ParkingSnapshot> {
    let (min_ac, min_dc) = read(CPMINCORES)?;
    let (max_ac, max_dc) = read(CPMAXCORES)?;
    Ok(ParkingSnapshot {
        scheme,
        min_ac,
        min_dc,
        max_ac,
        max_dc,
        min1: read(CPMINCORES1).ok(),
        max1: read(CPMAXCORES1).ok(),
    })
}

/// Windows Balanced plan GUID (source of the stock parking thresholds).
pub const BALANCED_SCHEME: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

/// Fallback stock thresholds used only when Windows' own Balanced defaults cannot be read.
pub const FALLBACK_STOCK: (u32, u32) = (10, 5);

/// Build the "Windows default parking" snapshot from the Balanced plan's factory defaults
/// (`read_default` → `PowerReadAC/DCDefaultIndex`), falling back to [`FALLBACK_STOCK`].
/// Max cores always 100% (Windows never caps max cores by default).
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
        |guid| power::read_power_setting_index(scheme, SUB_PROCESSOR, guid),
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
    // Windows' own default must be readable: no invented "stock" value is written.
    power::read_power_setting_default(BALANCED_SCHEME, SUB_PROCESSOR, CPMINCORES).map_err(|e| {
        crate::core::error::WinBlastError::Hardware(format!(
            "Windows' default core parking values could not be read, so nothing was changed ({e})"
        ))
    })?;
    let snap = stock_parking_snapshot_with(active, |guid| {
        power::read_power_setting_default(BALANCED_SCHEME, SUB_PROCESSOR, guid).ok()
    });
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
        assert_eq!(state.unparked_count + state.parked_count, state.total_cores);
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
}
