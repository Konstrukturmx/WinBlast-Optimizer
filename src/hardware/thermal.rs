//! CPU & GPU Thermal Telemetry, Throttling Sensor Detection & Fan Speed Monitoring.
//!
//! Every value is read in-process (performance counters, NVIDIA driver library, graphics kernel,
//! WMI), so a reading costs milliseconds and starts no other program. Honestly reports sensor
//! availability without displaying fabricated values.

use crate::hardware::fans::{self, FanReading};
use crate::hardware::thermal_modes::trusted_cpu_temp;
use crate::hardware::{cpu_temp, d3dkmt, nvml, pdh};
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
    /// Where the CPU temperature came from ("" = no CPU reading).
    #[serde(default)]
    pub cpu_temp_source: String,
    /// i18n key of the hint shown when no CPU sensor could be read ("" = none needed).
    #[serde(default)]
    pub cpu_hint_key: String,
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

        // 1. CPU: the CPU's own sensor (PawnIO driver, or a running sensor tool), otherwise the
        // ACPI thermal zone. A zone can be any sensor of the board, so it only counts as the CPU
        // when the value can be one (a constant 17 °C cannot).
        let zone = cpu_zone();
        let real_cpu = cpu_temp::read();
        let mut cpu_label = "";
        if let Some(r) = &real_cpu {
            snapshot.cpu_package_temp_c = r.celsius;
            snapshot.cpu_max_core_temp_c = r.sensors.iter().map(|s| s.1).fold(r.celsius, f32::max);
            snapshot.cpu_throttling_active = zone.and_then(|z| z.1);
            snapshot.sensors_available = true;
            snapshot.cpu_temp_source = r.source.label().to_string();
            cpu_label = r.source.label();
            let tj = r.tjmax.unwrap_or(95.0);
            snapshot.components.push(ComponentThermal {
                name: format!("CPU ({})", r.source.label()),
                current_temp_c: r.celsius,
                max_temp_c: tj,
                throttling: zone.and_then(|z| z.1).unwrap_or(false),
                fan_speed_pct: None,
                status: health(r.celsius, tj - 10.0, tj - 20.0, 60.0),
            });
            for (name, t) in &r.sensors {
                snapshot.components.push(ComponentThermal {
                    name: format!("CPU {name}"),
                    current_temp_c: *t,
                    max_temp_c: tj,
                    throttling: false,
                    fan_speed_pct: None,
                    status: health(*t, tj - 10.0, tj - 20.0, 60.0),
                });
            }
        } else {
            snapshot.cpu_hint_key = match cpu_temp::driver_state() {
                cpu_temp::DriverState::CannotOpen => "ThermalCpuNeedsAdmin",
                cpu_temp::DriverState::NotInstalled => "ThermalCpuNeedsDriver",
                _ => "",
            }
            .to_string();
            if let Some((temp, throttling)) = zone.filter(|(t, _)| trusted_cpu_temp(*t).is_some()) {
                snapshot.cpu_package_temp_c = temp;
                // Throttling comes from the "Throttle Reasons" counter only, never from a temperature.
                snapshot.cpu_throttling_active = throttling;
                snapshot.sensors_available = true;
                snapshot.cpu_temp_source = cpu_temp::CpuTempSource::AcpiZone.label().to_string();
                cpu_label = "CPU ACPI";
            }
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
        let nvidia_rows: Vec<GpuReading> = nvidia
            .iter()
            .map(|g| GpuReading {
                name: g.name.clone(),
                temp_c: g.temp_c,
                throttling: g.thermal_throttling,
                fan_pct: g.fans.iter().filter_map(|f| f.pct).max().map(|p| p as f32),
            })
            .collect();
        let adapter_rows: Vec<GpuReading> = adapters
            .iter()
            .map(|a| GpuReading { name: a.name.clone(), temp_c: a.temp_c, throttling: None, fan_pct: None })
            .collect();
        let gpus = merge_gpu_readings(&nvidia_rows, &adapter_rows);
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
            if !cpu_label.is_empty() {
                parts.push(cpu_label);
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

/// One graphics card reading from the NVIDIA driver library or the graphics kernel.
#[derive(Debug, Clone, PartialEq)]
struct GpuReading {
    name: String,
    temp_c: Option<f32>,
    throttling: Option<bool>,
    fan_pct: Option<f32>,
}

fn normalized_gpu_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Graphics cards with a temperature: the NVIDIA rows first (index 0 stays the discrete card),
/// then every graphics-kernel adapter that is not the same card as an NVIDIA row that already
/// produced a temperature. On hybrid laptops the integrated / AMD adapter therefore stays
/// listed, and a card NVIDIA reports without a temperature keeps the kernel's reading.
fn merge_gpu_readings(
    nvidia: &[GpuReading],
    adapters: &[GpuReading],
) -> Vec<(String, f32, Option<bool>, Option<f32>)> {
    let covered: Vec<String> = nvidia
        .iter()
        .filter(|g| g.temp_c.is_some())
        .map(|g| normalized_gpu_name(&g.name))
        .collect();
    // Same card: equal names, or one is the other without a vendor prefix
    // ("GeForce RTX 2080" vs "NVIDIA GeForce RTX 2080"), never "RTX 4060" vs "RTX 4060 Ti".
    let same_card = |a: &str| {
        let a = normalized_gpu_name(a);
        let suffix = |long: &str, short: &str| long.ends_with(&format!(" {short}"));
        covered
            .iter()
            .any(|n| !n.is_empty() && !a.is_empty() && (a == *n || suffix(&a, n) || suffix(n, &a)))
    };
    nvidia
        .iter()
        .filter_map(|g| Some((g.name.clone(), g.temp_c?, g.throttling, g.fan_pct)))
        .chain(
            adapters
                .iter()
                .filter(|a| !same_card(&a.name))
                .filter_map(|a| Some((a.name.clone(), a.temp_c?, None, None))),
        )
        .collect()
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
    cpu_temp::read().map(|r| r.celsius).or_else(|| cpu_zone().map(|(c, _)| c))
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
    fn reading(name: &str, temp_c: Option<f32>) -> super::GpuReading {
        super::GpuReading { name: name.to_string(), temp_c, throttling: None, fan_pct: None }
    }

    #[test]
    fn hybrid_gpus_keep_the_integrated_adapter() {
        let nvidia = [super::GpuReading {
            throttling: Some(false),
            fan_pct: Some(40.0),
            ..reading("NVIDIA GeForce RTX 4060 Laptop GPU", Some(61.0))
        }];
        let adapters = [
            reading("NVIDIA  GeForce RTX 4060 Laptop GPU", Some(60.0)),
            reading("AMD Radeon(TM) 780M", Some(48.0)),
            reading("Microsoft Basic Render Driver", None),
        ];
        let merged = super::merge_gpu_readings(&nvidia, &adapters);
        let names: Vec<&str> = merged.iter().map(|g| g.0.as_str()).collect();
        assert_eq!(names, ["NVIDIA GeForce RTX 4060 Laptop GPU", "AMD Radeon(TM) 780M"]);
        assert_eq!(merged[0].1, 61.0, "NVIDIA row first, with its own reading");
        assert_eq!(merged[0].2, Some(false));
        assert_eq!(merged[1].1, 48.0);
    }

    #[test]
    fn nvidia_without_temperature_keeps_the_kernel_reading() {
        let nvidia = [reading("NVIDIA GeForce GTX 1650", None)];
        let adapters = [reading("NVIDIA GeForce GTX 1650", Some(55.0)), reading("Intel(R) UHD Graphics", Some(50.0))];
        let merged = super::merge_gpu_readings(&nvidia, &adapters);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].0, "NVIDIA GeForce GTX 1650");
        assert_eq!(merged[0].1, 55.0);
        // No NVIDIA at all: every adapter with a temperature.
        assert_eq!(super::merge_gpu_readings(&[], &adapters).len(), 2);
        assert!(super::merge_gpu_readings(&[], &[]).is_empty());
        // A different model whose name merely starts the same stays listed.
        let rtx = [reading("NVIDIA GeForce RTX 4060", Some(60.0))];
        let ti = [reading("NVIDIA GeForce RTX 4060 Ti", Some(58.0)), reading("GeForce RTX 4060", Some(59.0))];
        let merged = super::merge_gpu_readings(&rtx, &ti);
        let names: Vec<&str> = merged.iter().map(|g| g.0.as_str()).collect();
        assert_eq!(names, ["NVIDIA GeForce RTX 4060", "NVIDIA GeForce RTX 4060 Ti"]);
    }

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
