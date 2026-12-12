//! Fan speeds: graphics card fans from the driver, chassis and CPU fans from whatever the PC
//! offers without a kernel driver.
//!
//! Chassis fans hang on the mainboard's monitoring chip, which Windows itself does not read. The
//! sources below are the ones that work from user mode: HWiNFO (shared memory), LibreHardwareMonitor
//! and OpenHardwareMonitor (WMI), the vendor interfaces of ASUS, HP and Dell, then the laptop
//! firmware of Lenovo, MSI and Acer and the ThinkPad embedded controller (`laptop_fans`). Nothing is
//! estimated: without a source the list is empty. Raw port access through firmware interfaces
//! (e.g. Gigabyte GSA1) is not used on purpose, a wrong write there can stop a fan.

use serde::{Deserialize, Serialize};

use super::wmi_lite::Wmi;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FanKind {
    Gpu,
    /// CPU, chassis and pump fans connected to the mainboard.
    Chassis,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FanReading {
    pub kind: FanKind,
    pub name: String,
    pub rpm: Option<u32>,
    pub pct: Option<u32>,
    /// Where the value comes from.
    pub source: String,
}

impl FanReading {
    /// `1200 RPM (45%)`; a reported 0 stays 0.
    pub fn value_text(&self) -> String {
        match (self.rpm, self.pct) {
            (Some(r), Some(p)) => format!("{r} RPM ({p}%)"),
            (Some(r), None) => format!("{r} RPM"),
            (None, Some(p)) => format!("{p}%"),
            (None, None) => "—".into(),
        }
    }
}

fn plausible(rpm: f64) -> Option<u32> {
    (rpm.is_finite() && (0.0..20_000.0).contains(&rpm)).then_some(rpm.round() as u32)
}

/// Graphics card fans. The NVIDIA driver reports each fan; other vendors one speed per card.
pub fn gpu_fans(nvidia: &[super::nvml::Gpu], adapters: &[super::d3dkmt::Adapter]) -> Vec<FanReading> {
    let mut out = Vec::new();
    for g in nvidia {
        // One speed per card from the graphics kernel, used when NVML has only percentages.
        let kernel = adapters.iter().find(|a| same_card(&a.name, &g.name)).and_then(|a| a.fan_rpm);
        for (i, f) in g.fans.iter().enumerate() {
            let name = if g.fans.len() > 1 { format!("{} #{}", g.name, i + 1) } else { g.name.clone() };
            // Fans that stand still report 0 %, then a missing speed is 0 as well.
            let rpm = f.rpm.or(if g.fans.len() == 1 { kernel } else { None });
            out.push(FanReading { kind: FanKind::Gpu, name, rpm, pct: f.pct, source: "NVIDIA".into() });
        }
    }
    for a in adapters {
        if nvidia.iter().any(|g| same_card(&a.name, &g.name)) {
            continue;
        }
        if let Some(rpm) = a.fan_rpm {
            out.push(FanReading {
                kind: FanKind::Gpu,
                name: a.name.clone(),
                rpm: Some(rpm),
                pct: None,
                source: "Windows".into(),
            });
        }
    }
    out
}

/// `NVIDIA GeForce RTX 5070` and `GeForce RTX 5070` are the same card.
fn same_card(a: &str, b: &str) -> bool {
    let n = |s: &str| s.to_ascii_lowercase().replace("nvidia ", "").trim().to_string();
    n(a) == n(b)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Hwinfo,
    /// LibreHardwareMonitor / OpenHardwareMonitor namespace.
    Monitor(&'static str, &'static str),
    Asus,
    Hp,
    Dell,
    /// Laptop firmware (see `laptop_fans`).
    Lenovo,
    Msi,
    Acer,
    /// Laptop embedded controller through PawnIO (ThinkPad).
    Ec,
}

const SOURCES: [Source; 10] = [
    Source::Hwinfo,
    Source::Monitor(r"root\LibreHardwareMonitor", "LibreHardwareMonitor"),
    Source::Monitor(r"root\OpenHardwareMonitor", "OpenHardwareMonitor"),
    Source::Asus,
    Source::Hp,
    Source::Dell,
    Source::Lenovo,
    Source::Msi,
    Source::Acer,
    Source::Ec,
];

/// A missing source is looked for again after this time (the user may start a monitor program).
const RETRY: std::time::Duration = std::time::Duration::from_secs(30);

/// Reads chassis fans and remembers which source works. One reader per thread at a time.
#[derive(Default)]
pub struct ChassisReader {
    working: Option<Source>,
    looked_at: Option<std::time::Instant>,
}

impl ChassisReader {
    pub fn read(&mut self) -> Vec<FanReading> {
        if let Some(s) = self.working {
            let r = read_source(s);
            if !r.is_empty() {
                return r;
            }
            self.working = None;
            self.looked_at = None;
        }
        if self.looked_at.is_some_and(|t| t.elapsed() < RETRY) {
            return Vec::new();
        }
        self.looked_at = Some(std::time::Instant::now());
        for s in SOURCES {
            let r = read_source(s);
            if !r.is_empty() {
                self.working = Some(s);
                return r;
            }
        }
        Vec::new()
    }
}

/// Shared reader of the process.
pub fn chassis_fans() -> Vec<FanReading> {
    static READER: std::sync::Mutex<Option<ChassisReader>> = std::sync::Mutex::new(None);
    let mut guard = READER.lock().unwrap_or_else(|p| p.into_inner());
    guard.get_or_insert_with(ChassisReader::default).read()
}

fn chassis(name: String, rpm: u32, source: &str) -> FanReading {
    FanReading { kind: FanKind::Chassis, name, rpm: Some(rpm), pct: None, source: source.into() }
}

fn read_source(s: Source) -> Vec<FanReading> {
    match s {
        Source::Hwinfo => hwinfo(),
        Source::Monitor(namespace, label) => monitor_rows(
            Wmi::connect(namespace)
                .and_then(|w| {
                    w.query(
                        "SELECT Name, Value, Parent FROM Sensor WHERE SensorType = 'Fan'",
                        &["Name", "Value", "Parent"],
                    )
                })
                .unwrap_or_default(),
            label,
        ),
        Source::Asus => asus(),
        Source::Hp => numeric_rows(
            Wmi::connect(r"root\HP\InstrumentedBIOS")
                .and_then(|w| {
                    // BaseUnits 19 = RPM.
                    w.query(
                        "SELECT Name, CurrentReading, UnitModifier FROM HPBIOS_BIOSNumericSensor WHERE BaseUnits = 19",
                        &["Name", "CurrentReading", "UnitModifier"],
                    )
                })
                .unwrap_or_default(),
            "HP",
        ),
        Source::Dell => numeric_rows(
            Wmi::connect(r"root\dcim\sysman")
                .and_then(|w| {
                    // SensorType 5 = tachometer.
                    w.query(
                        "SELECT ElementName, CurrentReading, UnitModifier FROM DCIM_NumericSensor WHERE SensorType = 5",
                        &["ElementName", "CurrentReading", "UnitModifier"],
                    )
                })
                .unwrap_or_default(),
            "Dell",
        ),
        Source::Lenovo => laptop(super::laptop_fans::lenovo(), "Lenovo"),
        Source::Msi => laptop(super::laptop_fans::msi(), "MSI"),
        Source::Acer => laptop(super::laptop_fans::acer(), "Acer"),
        Source::Ec if super::sensor_engine::plan().laptop_ec => laptop(super::laptop_fans::thinkpad_ec(), "ThinkPad EC"),
        Source::Ec => Vec::new(),
    }
}

fn laptop(fans: Vec<super::laptop_fans::Fan>, source: &str) -> Vec<FanReading> {
    fans.into_iter().map(|(name, rpm)| chassis(name, rpm, source)).collect()
}

/// Graphics cards are left out: their fans come from the driver.
fn monitor_rows(rows: Vec<Vec<Option<String>>>, label: &str) -> Vec<FanReading> {
    rows.into_iter()
        .filter_map(|r| {
            let parent = r.get(2)?.clone().unwrap_or_default().to_ascii_lowercase();
            if parent.contains("gpu") {
                return None;
            }
            let rpm = plausible(number(r.get(1)?.as_deref()?)?)?;
            Some(chassis(r.first()?.clone()?, rpm, label))
        })
        .collect()
}

/// WMI turns floating point numbers into text with the decimal sign of the Windows language.
fn number(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse().ok()
}

/// CIM numeric sensors: reading * 10^UnitModifier.
fn numeric_rows(rows: Vec<Vec<Option<String>>>, label: &str) -> Vec<FanReading> {
    rows.into_iter()
        .filter_map(|r| {
            let name = r.first()?.clone()?;
            let value = number(r.get(1)?.as_deref()?)?;
            let modifier: i32 = r.get(2).and_then(|m| m.as_deref()).and_then(|m| m.trim().parse().ok()).unwrap_or(0);
            let rpm = plausible(value * 10f64.powi(modifier.clamp(-6, 6)))?;
            Some(chassis(name, rpm, label))
        })
        .collect()
}

/// ASUS firmware devices that report a fan speed in hundreds of RPM.
const ASUS_FANS: [(i32, &str); 2] = [(0x0011_0013, "CPU"), (0x0011_0031, "Mid")];

/// Bit 16 = the device exists, low byte = RPM / 100. `None` = no such fan.
fn asus_rpm(status: u32) -> Option<u32> {
    (status & 0x0001_0000 != 0 && status & 0xFF != 0xFF).then_some((status & 0xFF) * 100)
}

fn asus() -> Vec<FanReading> {
    let Some(w) = Wmi::connect(r"root\wmi") else { return Vec::new() };
    let mut out = Vec::new();
    for (id, name) in ASUS_FANS {
        let Some(s) = w.call("AsusAtkWmi_WMNB", "DSTS", &[("Device_ID", id)], "device_status") else {
            break;
        };
        let status = s.trim().parse::<i64>().map(|v| v as u32).unwrap_or(0);
        if let Some(rpm) = asus_rpm(status) {
            out.push(chassis(name.into(), rpm, "ASUS"));
        }
    }
    out
}

// ── HWiNFO shared memory ────────────────────────────────────────────────────

const HWINFO_READING_FAN: u32 = 3;

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn f64_at(b: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(b.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

fn str_at(b: &[u8], at: usize, len: usize) -> Option<String> {
    let s = b.get(at..at.checked_add(len)?)?;
    let end = s.iter().position(|&c| c == 0).unwrap_or(len);
    Some(s[..end].iter().map(|&c| c as char).collect())
}

/// Fan readings in HWiNFO's shared memory block. Every offset comes from the block itself and is
/// checked against its size.
pub fn parse_hwinfo(b: &[u8]) -> Vec<FanReading> {
    let read = || -> Option<Vec<FanReading>> {
        // "HWiS"; "DEAD" while HWiNFO closes.
        if b.get(..4)? != b"HWiS" && b.get(..4)? != b"SiWH" {
            return None;
        }
        let sensors_at = u32_at(b, 20)? as usize;
        let sensor_size = u32_at(b, 24)? as usize;
        let sensors = u32_at(b, 28)? as usize;
        let readings_at = u32_at(b, 32)? as usize;
        let reading_size = u32_at(b, 36)? as usize;
        let readings = (u32_at(b, 40)? as usize).min(10_000);
        if reading_size < 292 || sensor_size < 264 {
            return None;
        }
        let mut out = Vec::new();
        for i in 0..readings {
            let at = readings_at.checked_add(i.checked_mul(reading_size)?)?;
            if u32_at(b, at)? != HWINFO_READING_FAN {
                continue;
            }
            let sensor = u32_at(b, at + 4)? as usize;
            let owner = if sensor < sensors {
                str_at(b, sensors_at.checked_add(sensor.checked_mul(sensor_size)?)?.checked_add(136)?, 128)?
            } else {
                String::new()
            };
            if owner.to_ascii_lowercase().contains("gpu") {
                continue;
            }
            let label = str_at(b, at + 140, 128)?;
            let unit = str_at(b, at + 268, 16)?;
            if !unit.eq_ignore_ascii_case("RPM") {
                continue;
            }
            if let Some(rpm) = plausible(f64_at(b, at + 284)?) {
                out.push(chassis(label, rpm, "HWiNFO"));
            }
        }
        Some(out)
    };
    read().unwrap_or_default()
}

fn hwinfo() -> Vec<FanReading> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Memory::{
        MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery, FILE_MAP_READ, MEMORY_BASIC_INFORMATION,
    };
    unsafe {
        let Ok(map) = OpenFileMappingW(FILE_MAP_READ.0, false, windows::core::w!("Global\\HWiNFO_SENS_SM2")) else {
            return Vec::new();
        };
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        let mut out = Vec::new();
        if !view.Value.is_null() {
            let mut info = MEMORY_BASIC_INFORMATION::default();
            let size = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
            if VirtualQuery(Some(view.Value), &mut info, size) != 0 {
                // Copied byte by byte out of memory another program writes to.
                let mut copy = vec![0u8; info.RegionSize.min(16 * 1024 * 1024)];
                std::ptr::copy_nonoverlapping(view.Value.cast::<u8>(), copy.as_mut_ptr(), copy.len());
                out = parse_hwinfo(&copy);
            }
            let _ = UnmapViewOfFile(view);
        }
        let _ = CloseHandle(map);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::{d3dkmt::Adapter, nvml};

    fn gpu(name: &str, fans: Vec<nvml::Fan>) -> nvml::Gpu {
        nvml::Gpu { name: name.into(), temp_c: Some(40.0), thermal_throttling: None, fans }
    }

    #[test]
    fn gpu_fans_are_not_listed_twice_and_stay_empty_without_a_source() {
        assert!(gpu_fans(&[], &[]).is_empty());
        let n = [gpu("NVIDIA GeForce RTX 5070", vec![nvml::Fan { pct: Some(0), rpm: None }])];
        let a = [
            Adapter { name: "NVIDIA GeForce RTX 5070".into(), temp_c: None, fan_rpm: Some(900) },
            Adapter { name: "AMD Radeon RX 7600".into(), temp_c: None, fan_rpm: Some(1100) },
            Adapter { name: "Intel UHD".into(), temp_c: None, fan_rpm: None },
        ];
        let f = gpu_fans(&n, &a);
        assert_eq!(f.len(), 2, "{f:?}");
        assert_eq!(f[0].value_text(), "900 RPM (0%)");
        assert_eq!(f[1].value_text(), "1100 RPM");
        // Several fans: the one kernel value belongs to no single fan.
        let two = vec![nvml::Fan { pct: Some(30), rpm: None }, nvml::Fan { pct: Some(31), rpm: Some(800) }];
        let f = gpu_fans(&[gpu("NVIDIA GeForce RTX 5070", two)], &a[..1]);
        assert_eq!(f[0].value_text(), "30%");
        assert_eq!(f[1].value_text(), "800 RPM (31%)");
        assert!(f[0].name.ends_with("#1"));
    }

    #[test]
    fn monitor_rows_skip_gpus_and_nonsense() {
        let row = |n: &str, v: Option<&str>, p: &str| vec![Some(n.to_string()), v.map(String::from), Some(p.to_string())];
        let r = monitor_rows(
            vec![
                row("Fan #1", Some("812.4"), "/lpc/it8689e/0"),
                row("Fan #2", Some("812,6"), "/lpc/it8689e/0"),
                row("GPU Fan", Some("1500"), "/gpu-nvidia/0"),
                row("Fan #3", None, "/lpc/it8689e/0"),
                row("Fan #4", Some("NaN"), "/lpc/it8689e/0"),
                row("Fan #5", Some("-1"), "/lpc/it8689e/0"),
                row("Fan #6", Some("0"), "/lpc/it8689e/0"),
            ],
            "LibreHardwareMonitor",
        );
        let v: Vec<_> = r.iter().map(|f| (f.name.as_str(), f.rpm)).collect();
        assert_eq!(v, vec![("Fan #1", Some(812)), ("Fan #2", Some(813)), ("Fan #6", Some(0))]);
    }

    #[test]
    fn numeric_rows_use_the_unit_modifier() {
        let r = numeric_rows(
            vec![
                vec![Some("CPU Fan".into()), Some("1230".into()), Some("0".into())],
                vec![Some("Chassis".into()), Some("95".into()), Some("1".into())],
                vec![Some("Bad".into()), Some("5".into()), Some("99".into())],
                vec![None, Some("5".into()), None],
            ],
            "HP",
        );
        let v: Vec<_> = r.iter().map(|f| f.rpm).collect();
        assert_eq!(v, vec![Some(1230), Some(950)]);
    }

    #[test]
    fn asus_status_word() {
        assert_eq!(asus_rpm(0x0001_0017), Some(2300));
        assert_eq!(asus_rpm(0x0001_0000), Some(0));
        assert_eq!(asus_rpm(0x0000_0017), None);
        assert_eq!(asus_rpm(0x0001_00FF), None);
    }

    fn block(readings: &[(u32, &str, &str, f64)]) -> Vec<u8> {
        let sensors_at = 44usize;
        let readings_at = sensors_at + 264;
        let mut b = vec![0u8; readings_at + readings.len() * 316];
        b[..4].copy_from_slice(b"HWiS");
        let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(20, sensors_at as u32);
        put(24, 264);
        put(28, 1);
        put(32, readings_at as u32);
        put(36, 316);
        put(40, readings.len() as u32);
        b[sensors_at + 136..sensors_at + 136 + 7].copy_from_slice(b"ITE8689");
        for (i, (kind, label, unit, value)) in readings.iter().enumerate() {
            let at = readings_at + i * 316;
            b[at..at + 4].copy_from_slice(&kind.to_le_bytes());
            b[at + 140..at + 140 + label.len()].copy_from_slice(label.as_bytes());
            b[at + 268..at + 268 + unit.len()].copy_from_slice(unit.as_bytes());
            b[at + 284..at + 292].copy_from_slice(&value.to_le_bytes());
        }
        b
    }

    #[test]
    fn hwinfo_block_is_parsed_and_any_damage_is_survived() {
        let b = block(&[(3, "Chassis1", "RPM", 903.0), (1, "CPU", "C", 50.0), (3, "Pump", "RPM", 2400.2), (3, "Duty", "%", 40.0)]);
        let f = parse_hwinfo(&b);
        assert_eq!(f.iter().map(|f| (f.name.as_str(), f.rpm)).collect::<Vec<_>>(), vec![("Chassis1", Some(903)), ("Pump", Some(2400))]);
        assert!(parse_hwinfo(b"DEAD").is_empty());
        assert!(parse_hwinfo(&[]).is_empty());
        for cut in 0..b.len() {
            let _ = parse_hwinfo(&b[..cut]);
        }
        // Offsets and counts far outside the block.
        for at in [20usize, 24, 28, 32, 36, 40] {
            let mut c = b.clone();
            c[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            let _ = parse_hwinfo(&c);
        }
    }

    #[test]
    fn reading_this_pc_never_panics() {
        std::thread::spawn(|| {
            let mut r = ChassisReader::default();
            for f in r.read() {
                println!("{f:?}");
                assert_eq!(f.kind, FanKind::Chassis);
            }
            // A missing source is not looked for again at once.
            let t = std::time::Instant::now();
            let again = r.read();
            if r.working.is_none() {
                assert!(again.is_empty() && t.elapsed() < std::time::Duration::from_millis(50));
            }
        })
        .join()
        .unwrap();
    }
}
