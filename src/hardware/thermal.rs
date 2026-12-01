//! CPU & GPU Thermal Telemetry, Throttling Sensor Detection & Fan Speed Monitoring.
//!
//! Every value is read in-process (performance counters, NVIDIA driver library, graphics kernel,
//! WMI), so a reading costs milliseconds and starts no other program. Honestly reports sensor
//! availability without displaying fabricated values.

use crate::hardware::fans::{self, FanReading};
use crate::hardware::thermal_modes::trusted_cpu_temp;
use crate::hardware::{d3dkmt, nvml, pdh};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// Thermal status of a major system component.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentThermal {
    pub name: String,
    pub current_temp_c: f32,
    pub max_temp_c: f32,
    pub throttling: bool,
    pub fan_speed_pct: Option<f32>,
    pub status: ThermalHealth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThermalHealth {
    Cool,    // < 60°C
    Optimal, // 60-75°C
    Warm,    // 75-85°C
    Hot,     // > 85°C
}

impl ThermalHealth {
    pub const fn label(self) -> &'static str {
        match self {
            ThermalHealth::Cool => "❄️ Cool",
            ThermalHealth::Optimal => "🟢 Optimal",
            ThermalHealth::Warm => "🟡 Warm",
            ThermalHealth::Hot => "🔥 Hot",
        }
    }
}

/// System-wide thermal snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SystemThermalSnapshot {
    pub sensors_available: bool,
    pub cpu_package_temp_c: f32,
    pub cpu_max_core_temp_c: f32,
    /// `None` = nothing reports it.
    pub cpu_throttling_active: Option<bool>,
    pub gpu_core_temp_c: f32,
    pub gpu_hotspot_temp_c: f32,
    pub gpu_throttling_active: Option<bool>,
    pub ambient_estimate_c: f32,
    pub status_message: String,
    pub components: Vec<ComponentThermal>,
    /// Graphics card and chassis fans; empty = this PC offers no reading.
    #[serde(default)]
    pub fans: Vec<FanReading>,
}

fn health(t: f32, hot: f32, warm: f32, optimal: f32) -> ThermalHealth {
    if t > hot {
        ThermalHealth::Hot
    } else if t > warm {
        ThermalHealth::Warm
    } else if t > optimal {
        ThermalHealth::Optimal
    } else {
        ThermalHealth::Cool
    }
}

impl SystemThermalSnapshot {
    /// Read temperatures and fan speeds of CPU, graphics cards, disks and chassis.
    pub fn read() -> Self {
        let mut snapshot = Self {
            status_message: "Sensors require OEM driver or kernel-level access. WinBlast0 displays authentic telemetry only.".to_string(),
            ..Default::default()
        };

        // 1. ACPI thermal zones. One reading per zone; a per-core maximum is not measured here.
        // A zone can be any sensor of the board, so it only counts as the CPU when the value can
        // be one (a constant 17 °C cannot).
        let zone = cpu_zone();
        let cpu = zone.filter(|(t, _)| trusted_cpu_temp(*t).is_some());
        if let Some((temp, throttling)) = cpu {
            snapshot.cpu_package_temp_c = temp;
            // Throttling comes from the "Throttle Reasons" counter only, never from a temperature.
            snapshot.cpu_throttling_active = throttling;
            snapshot.sensors_available = true;
        }
        if let Some((temp, throttling)) = zone {
            snapshot.components.push(ComponentThermal {
                name: "ACPI thermal zone".to_string(),
                current_temp_c: temp,
                max_temp_c: 100.0,
                throttling: throttling.unwrap_or(false),
                fan_speed_pct: None,
                status: health(temp, 85.0, 75.0, 60.0),
            });
        }

        // 2. Graphics cards: NVIDIA driver library, otherwise the graphics kernel (every vendor).
        let nvidia = nvml::gpus();
        let adapters = d3dkmt::adapters();
        let gpus: Vec<(String, f32, Option<bool>, Option<f32>)> = if nvidia.iter().any(|g| g.temp_c.is_some()) {
            nvidia
                .iter()
                .filter_map(|g| {
                    let pct = g.fans.iter().filter_map(|f| f.pct).max().map(|p| p as f32);
                    Some((g.name.clone(), g.temp_c?, g.thermal_throttling, pct))
                })
                .collect()
        } else {
            adapters.iter().filter_map(|a| Some((a.name.clone(), a.temp_c?, None, None))).collect()
        };
        for (i, (name, temp, throttling, fan_pct)) in gpus.into_iter().enumerate() {
            snapshot.sensors_available = true;
            if i == 0 {
                snapshot.gpu_core_temp_c = temp;
                snapshot.gpu_throttling_active = throttling;
            }
            snapshot.components.push(ComponentThermal {
                name,
                current_temp_c: temp,
                max_temp_c: 90.0,
                throttling: throttling.unwrap_or(false),
                fan_speed_pct: fan_pct,
                status: health(temp, 83.0, 72.0, 55.0),
            });
        }

        // 3. Fans
        snapshot.fans = fans::gpu_fans(&nvidia, &adapters);
        snapshot.fans.extend(fans::chassis_fans());

        // 4. Physical Storage SMART thermal sensors (probe cached for 60 s: it opens every disk)
        for drive in cached_disk_report().drives {
            if drive.temperature_c > 0.0 {
                snapshot.components.push(ComponentThermal {
                    name: format!("Disk {}: {} (SMART)", drive.index, drive.model),
                    current_temp_c: drive.temperature_c,
                    max_temp_c: 75.0,
                    throttling: false,
                    fan_speed_pct: None,
                    status: health(drive.temperature_c, 65.0, 50.0, 40.0),
                });
            }
        }

        if snapshot.sensors_available {
            let mut parts = Vec::new();
            if cpu.is_some() {
                parts.push("CPU ACPI");
            }
            if snapshot.gpu_core_temp_c > 0.0 {
                parts.push("GPU Hardware");
            }
            snapshot.status_message = format!("Live telemetry active ({})", parts.join(" + "));
            // No ambient estimate: there is no ambient sensor, and "CPU - 10 °C" is not one.
        }

        snapshot
    }
}

/// Counter that is opened once and kept; `Some(None)` = this PC does not have it.
type Kept<T> = Mutex<Option<Option<T>>>;

fn kept<T, R>(slot: &Kept<T>, open: fn() -> Option<T>, read: impl FnOnce(&mut T) -> Option<R>) -> Option<R> {
    let mut guard = slot.lock().unwrap_or_else(|p| p.into_inner());
    read(guard.get_or_insert_with(open).as_mut()?)
}

/// Hottest ACPI zone and whether Windows reports throttling.
fn cpu_zone() -> Option<(f32, Option<bool>)> {
    static ZONES: Kept<pdh::ThermalZones> = Mutex::new(None);
    kept(&ZONES, pdh::ThermalZones::new, |z| z.sample())
}

/// Lightweight CPU temperature read for the automatic thermal mode (no GPU / disk probes).
/// Returns the raw reading; callers decide whether it is trustworthy
/// ([`crate::hardware::thermal_modes::trusted_cpu_temp`]).
pub fn read_cpu_temp() -> Option<f32> {
    cpu_zone().map(|(c, _)| c)
}

/// Load of the busiest graphics engine (%); the first reading has no earlier one to compare with.
pub fn read_gpu_load() -> Option<f32> {
    static LOAD: Kept<pdh::GpuLoad> = Mutex::new(None);
    kept(&LOAD, pdh::GpuLoad::new, |l| l.sample())
}

/// The disk report used for drive temperatures, re-probed at most once a minute (D4).
fn cached_disk_report() -> crate::hardware::disks::DiskSubsystemReport {
    static CACHE: Mutex<Option<(std::time::Instant, crate::hardware::disks::DiskSubsystemReport)>> = Mutex::new(None);
    let mut guard = CACHE.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((at, report)) = guard.as_ref() {
        if at.elapsed() < std::time::Duration::from_secs(60) {
            return report.clone();
        }
    }
    let report = crate::hardware::disks::DiskSubsystemReport::probe();
    *guard = Some((std::time::Instant::now(), report.clone()));
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_thermal_snapshot_read_no_panic() {
        let snapshot = SystemThermalSnapshot::read();
        assert!(!snapshot.status_message.is_empty());
        if snapshot.sensors_available {
            assert!(snapshot.cpu_package_temp_c > 0.0 || snapshot.gpu_core_temp_c > 0.0);
        }
    }

    #[test]
    fn test_thermal_health_labels() {
        assert_eq!(ThermalHealth::Cool.label(), "❄️ Cool");
        assert_eq!(ThermalHealth::Optimal.label(), "🟢 Optimal");
        assert_eq!(ThermalHealth::Warm.label(), "🟡 Warm");
        assert_eq!(ThermalHealth::Hot.label(), "🔥 Hot");
    }
}
