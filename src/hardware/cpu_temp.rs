//! CPU temperature from the sources that really measure it (1.9.0).
//!
//! Desktop boards rarely expose the CPU in an ACPI thermal zone (many report a fixed value), and
//! Windows has no public CPU temperature API. Every tool that shows a real value reads the CPU's
//! own sensor through a signed kernel driver (HWiNFO, Ryzen Master, NVIDIA's FrameView driver,
//! LibreHardwareMonitor through PawnIO). WinBlast0 uses the same sources, in this order:
//!
//! 1. **PawnIO** (signed open-source driver, <https://pawnio.eu>) with its signed modules, which
//!    WinBlast0 ships in `assets/pawnio` (LGPL-2.1):
//!    - AMD family 17h–1Ah (Zen 1–5): Tctl/Tdie from SMN `0x59800`, per-CCD sensors.
//!    - AMD family 10h–16h: northbridge register D18F3xA4 (or the SMU copy on 15h models 60h/70h).
//!    - AMD family 0Fh: THERMTRIP register per core.
//!    - Intel: digital thermal sensor MSRs (package `0x1B1`, core `0x19C`, TjMax `0x1A2`).
//! 2. Shared memory of a running sensor tool: HWiNFO, Core Temp, AIDA64.
//! 3. LibreHardwareMonitor / OpenHardwareMonitor WMI.
//!
//! The ACPI thermal zone stays the last fallback in [`crate::hardware::thermal`]. Nothing here
//! makes up a value: a source that cannot read returns `None`.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Where a CPU temperature came from (shown next to the value).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuTempSource {
    PawnIo,
    HwInfo,
    CoreTemp,
    Aida64,
    LibreHardwareMonitor,
    AcpiZone,
}

impl CpuTempSource {
    pub const fn label(self) -> &'static str {
        match self {
            CpuTempSource::PawnIo => "CPU sensor (PawnIO driver)",
            CpuTempSource::HwInfo => "HWiNFO",
            CpuTempSource::CoreTemp => "Core Temp",
            CpuTempSource::Aida64 => "AIDA64",
            CpuTempSource::LibreHardwareMonitor => "LibreHardwareMonitor",
            CpuTempSource::AcpiZone => "ACPI thermal zone",
        }
    }
}

/// One CPU temperature reading.
#[derive(Debug, Clone, PartialEq)]
pub struct CpuTemp {
    /// The value to act on: Tctl/Tdie on AMD, package (or hottest core) on Intel.
    pub celsius: f32,
    pub source: CpuTempSource,
    /// Extra sensors (CCDs or cores) with their names.
    pub sensors: Vec<(String, f32)>,
    /// Temperature at which the CPU throttles itself, when known.
    pub tjmax: Option<f32>,
}

pub use super::pawnio::{pawnio_installed, DriverState};
use super::pawnio::{Module, PciLock};

// ── Decoding (pure, unit-tested) ─────────────────────────────────────────────

/// AMD Zen `THM_TCON_CUR_TMP` (SMN 0x59800): bits 31:21 in 1/8 °C, minus 49 °C when the
/// range-select bit (19) is set or CurTmpTjSel (17:16) is 11b.
pub fn zen_tctl(raw: u32) -> f32 {
    let mut t = (raw >> 21) as f32 * 0.125;
    if raw & 0x8_0000 != 0 || raw & 0x3_0000 == 0x3_0000 {
        t -= 49.0;
    }
    t
}

/// AMD Zen per-CCD sensor: 11:0 in 1/8 °C minus 305 °C. Turin also has a valid bit (11).
pub fn zen_ccd(raw: u32, turin: bool) -> Option<f32> {
    let v = raw & 0xFFF;
    if v == 0 || (turin && raw & 0x800 == 0) {
        return None;
    }
    let t = v as f32 * 0.125 - 305.0;
    (t > 0.0 && t < 125.0).then_some(t)
}

/// Tctl → Tdie offset of the first Zen parts (k10temp table); 0 for everything newer.
pub fn zen_tdie_offset(brand: &str) -> f32 {
    let b = brand.to_ascii_uppercase();
    if ["1600X", "1700X", "1800X"].iter().any(|m| b.contains(m)) {
        -20.0
    } else if b.contains("THREADRIPPER") && (b.contains(" 19") || b.contains(" 29")) {
        -27.0
    } else if b.contains("2700X") {
        -10.0
    } else {
        0.0
    }
}

/// AMD family 10h–16h D18F3xA4 "Reported Temperature Control": CurTmp 31:21 in 1/8 °C,
/// minus 49 °C when CurTmpTjSel (17:16) is 11b. Family 15h models 0x–0Fh only have 0.5 °C steps.
pub fn k10_temp(raw: u32, family: u32, model: u32) -> f32 {
    let mask = if family == 0x15 && model & 0xF0 == 0 { 0x7FC } else { 0x7FF };
    let mut t = ((raw >> 21) & mask) as f32 / 8.0;
    if raw & 0x3_0000 == 0x3_0000 {
        t -= 49.0;
    }
    t
}

/// AMD family 0Fh THERMTRIP status: 23:16 plus −49 °C (−28 °C on 65 nm AM2+ models).
pub fn k8_temp(raw: u32, model: u32) -> f32 {
    let offset = if model >= 0x69 && model != 0xC1 && model != 0x6C && model != 0x7C { -28.0 } else { -49.0 };
    ((raw >> 16) & 0xFF) as f32 + offset
}

/// Intel `IA32_TEMPERATURE_TARGET` bits 23:16 (TjMax); `None` when the CPU leaves it empty.
pub fn intel_tjmax(raw: u64) -> Option<f32> {
    let t = ((raw >> 16) & 0xFF) as f32;
    (t >= 60.0).then_some(t)
}

/// Intel thermal status MSR (core 0x19C / package 0x1B1): valid bit 31, distance to TjMax 22:16.
pub fn intel_temp(raw: u64, tjmax: f32) -> Option<f32> {
    (raw & 0x8000_0000 != 0).then_some(tjmax - ((raw >> 16) & 0x7F) as f32)
}

/// The CPU temperature in AIDA64's sensor text (`<temp><id>TCPUPKG</id>…<value>51</value>`).
pub fn parse_aida(text: &str) -> Option<f32> {
    let value_of = |id: &str| -> Option<f32> {
        let at = text.find(&format!("<id>{id}</id>"))?;
        let rest = &text[at..];
        let end = rest.find("</temp>").unwrap_or(rest.len());
        let item = &rest[..end];
        let v = item.split("<value>").nth(1)?.split("</value>").next()?;
        v.trim().replace(',', ".").parse().ok()
    };
    ["TCPUPKG", "TCPUDIO", "TCPU"].iter().find_map(|id| value_of(id))
}

/// Best CPU reading among sensor-tool labels (HWiNFO / LibreHardwareMonitor names).
pub fn pick_cpu_label<'a>(readings: impl IntoIterator<Item = (&'a str, f32)>) -> Option<f32> {
    const PRIORITY: [&str; 9] = [
        "CPU (Tctl/Tdie)",
        "Core (Tctl/Tdie)",
        "CPU Package",
        "CPU (Tdie)",
        "Core (Tdie)",
        "CPU (Tctl)",
        "Core (Tctl)",
        "CPU Die (average)",
        "Core Max",
    ];
    let mut best: Option<(usize, f32)> = None;
    for (label, v) in readings {
        if !(v.is_finite() && v > 0.0 && v < 150.0) {
            continue;
        }
        if let Some(rank) = PRIORITY.iter().position(|p| label.trim().eq_ignore_ascii_case(p)) {
            if best.is_none_or(|(r, _)| rank < r) {
                best = Some((rank, v));
            }
        }
    }
    best.map(|(_, v)| v)
}

/// Core Temp shared data → hottest core in °C.
pub fn core_temp_max(temps: &[f32], tjmax: &[u32], cores_per_cpu: usize, delta_to_tjmax: bool, fahrenheit: bool) -> Option<f32> {
    let per = cores_per_cpu.max(1);
    temps
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            // Delta mode without that CPU's TjMax: no reading (never a guessed TjMax).
            let mut c = if delta_to_tjmax {
                tjmax.get(i / per).filter(|&&j| j > 0).map_or(f32::NAN, |&j| j as f32 - t)
            } else {
                t
            };
            if fahrenheit && !delta_to_tjmax {
                c = (c - 32.0) * 5.0 / 9.0;
            }
            c
        })
        .filter(|c| c.is_finite() && *c > 0.0 && *c < 150.0)
        .reduce(f32::max)
}

// ── Processor identity ───────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuId {
    pub vendor: String,
    pub family: u32,
    pub model: u32,
    pub brand: String,
    /// CPUID 6 EAX bit 0 / bit 6 (Intel digital thermal sensor, package sensor).
    pub dts: bool,
    pub pkg_dts: bool,
}

#[cfg(target_arch = "x86_64")]
pub fn cpuid() -> CpuId {
    use std::arch::x86_64::__cpuid;
    let l0 = __cpuid(0);
    let mut v = Vec::with_capacity(12);
    for r in [l0.ebx, l0.edx, l0.ecx] {
        v.extend_from_slice(&r.to_le_bytes());
    }
    let vendor = String::from_utf8_lossy(&v).into_owned();
    let l1 = __cpuid(1);
    let base_family = (l1.eax >> 8) & 0xF;
    let family = if base_family == 0xF { base_family + ((l1.eax >> 20) & 0xFF) } else { base_family };
    let mut model = (l1.eax >> 4) & 0xF;
    if base_family == 0xF || base_family == 6 {
        model |= (l1.eax >> 12) & 0xF0;
    }
    let (dts, pkg_dts) = if l0.eax >= 6 {
        let l6 = __cpuid(6);
        (l6.eax & 1 != 0, l6.eax & 0x40 != 0)
    } else {
        (false, false)
    };
    let ext = __cpuid(0x8000_0000).eax;
    let mut b = Vec::with_capacity(48);
    if ext >= 0x8000_0004 {
        for leaf in 0x8000_0002u32..=0x8000_0004 {
            let r = __cpuid(leaf);
            for x in [r.eax, r.ebx, r.ecx, r.edx] {
                b.extend_from_slice(&x.to_le_bytes());
            }
        }
    }
    let brand = String::from_utf8_lossy(&b).trim_matches(char::from(0)).trim().to_string();
    CpuId { vendor, family, model, brand, dts, pkg_dts }
}

#[cfg(not(target_arch = "x86_64"))]
pub fn cpuid() -> CpuId {
    CpuId { vendor: String::new(), family: 0, model: 0, brand: String::new(), dts: false, pkg_dts: false }
}

// ── PawnIO ───────────────────────────────────────────────────────────────────

const MOD_AMD17: &[u8] = include_bytes!("../../assets/pawnio/AMDFamily17.bin");
const MOD_AMD10: &[u8] = include_bytes!("../../assets/pawnio/AMDFamily10.bin");
const MOD_AMD0F: &[u8] = include_bytes!("../../assets/pawnio/AMDFamily0F.bin");
const MOD_INTEL: &[u8] = include_bytes!("../../assets/pawnio/IntelMSR.bin");

enum Driver {
    Zen { m: Module, ccd_base: u32, ccds: u32, turin: bool, offset: f32 },
    K10 { m: Module, family: u32, model: u32, smu: bool },
    K8 { m: Module, model: u32 },
    Intel { m: Module, pkg: bool, tjmax: f32 },
}

fn open_driver(id: &CpuId) -> std::result::Result<Driver, DriverState> {
    match id.vendor.as_str() {
        "AuthenticAMD" | "HygonGenuine" => match id.family {
            0x17..=0x1A => {
                let m = Module::open(MOD_AMD17)?;
                let (f, md) = (id.family, id.model);
                let turin = f == 0x1A && md <= 0x2F;
                let ccd_base = if turin {
                    0x599F0
                } else if md == 0x61 || md == 0x44 || (f == 0x19 && md & 0xF0 == 0x60) {
                    0x59B08
                } else {
                    0x59954
                };
                let multi_ccd = turin
                    || (f == 0x17 && matches!(md, 0x01 | 0x08 | 0x11 | 0x18 | 0x31 | 0x71))
                    || (f == 0x19 && matches!(md, 0x01 | 0x08 | 0x21 | 0x61))
                    || (f == 0x1A && md == 0x44);
                let ccds = if !multi_ccd { 0 } else if turin { 16 } else { 8 };
                Ok(Driver::Zen { m, ccd_base, ccds, turin, offset: zen_tdie_offset(&id.brand) })
            }
            0x10..=0x16 => {
                let m = Module::open(MOD_AMD10)?;
                let smu = id.family == 0x15 && matches!(id.model & 0xF0, 0x60 | 0x70);
                Ok(Driver::K10 { m, family: id.family, model: id.model, smu })
            }
            0x0F => Ok(Driver::K8 { m: Module::open(MOD_AMD0F)?, model: id.model }),
            _ => Err(DriverState::UnsupportedCpu),
        },
        "GenuineIntel" if id.dts => {
            let m = Module::open(MOD_INTEL)?;
            // Temperatures are TjMax minus the sensor's distance to it. Without the processor's
            // own TjMax (Core 2 and older) a reading would rest on a guess: use another source.
            let Some(tjmax) = m.one("ioctl_read_msr", &[0x1A2]).and_then(intel_tjmax) else {
                tracing::info!("Intel TjMax is not readable; the PawnIO CPU temperature is not used");
                return Err(DriverState::UnsupportedCpu);
            };
            Ok(Driver::Intel { m, pkg: id.pkg_dts, tjmax })
        }
        _ => Err(DriverState::UnsupportedCpu),
    }
}

/// Intel bus clock in kHz for the nominal ratio of `MSR_PLATFORM_INFO` (0xCE), by family 6
/// model: 133.33 MHz on Nehalem and Westmere, 100 MHz from Sandy Bridge on. `None` for models
/// whose bus clock is not fixed (Silvermont, Airmont) or that have no such register (Core 2 and
/// older) (pure, for tests).
pub fn intel_bus_khz(family: u32, model: u32) -> Option<u32> {
    if family != 6 {
        return None;
    }
    match model {
        0x1A | 0x1E | 0x1F | 0x2E | 0x25 | 0x2C | 0x2F => Some(133_333),
        0x37 | 0x4A | 0x4C | 0x4D | 0x5A | 0x5D => None,
        m if m >= 0x2A => Some(100_000),
        _ => None,
    }
}

/// Nominal clock from Intel `MSR_PLATFORM_INFO` bits 15:8 (pure, for tests).
pub fn intel_nominal_mhz(platform_info: u64, bus_khz: u32) -> Option<u32> {
    let ratio = ((platform_info >> 8) & 0xFF) as u32;
    (ratio > 0).then(|| (ratio * bus_khz + 500) / 1000)
}

/// Nominal clock from AMD's P0 state register `0xC001_0064` (pure, for tests). `None` when the
/// state is disabled or the family's encoding is not known here.
pub fn amd_p0_mhz(p0: u64, family: u32) -> Option<u32> {
    if p0 >> 63 == 0 {
        return None;
    }
    match family {
        // Zen 1-4: CpuFid 7:0 × 200 / CpuDfsId 13:8.
        0x17 | 0x19 => {
            let (fid, dfs) = ((p0 & 0xFF) as u32, ((p0 >> 8) & 0x3F) as u32);
            (fid > 0 && dfs > 0).then(|| fid * 200 / dfs)
        }
        // Zen 5: CpuFid 11:0 × 5 MHz.
        0x1A => Some(((p0 & 0xFFF) as u32) * 5).filter(|m| *m > 0),
        // K10, Bulldozer, Jaguar: 100 × (CpuFid 5:0 + 16) / 2^CpuDid 8:6.
        0x10 | 0x15 | 0x16 => {
            let (fid, did) = ((p0 & 0x3F) as u32, ((p0 >> 6) & 0x7) as u32);
            (did <= 4).then(|| (100 * (fid + 0x10)) >> did)
        }
        _ => None,
    }
}

/// Nominal clock read from the processor through PawnIO, when it is installed.
pub fn msr_nominal_mhz() -> Option<u32> {
    if !super::pawnio::pawnio_installed() {
        return None;
    }
    let id = cpuid();
    match id.vendor.as_str() {
        "GenuineIntel" => {
            let bus = intel_bus_khz(id.family, id.model)?;
            let m = Module::open(MOD_INTEL).ok()?;
            intel_nominal_mhz(m.one("ioctl_read_msr", &[0xCE])?, bus)
        }
        "AuthenticAMD" | "HygonGenuine" => {
            let blob = match id.family {
                0x17..=0x1A => MOD_AMD17,
                0x10 | 0x15 | 0x16 => MOD_AMD10,
                _ => return None,
            };
            let m = Module::open(blob).ok()?;
            amd_p0_mhz(m.one("ioctl_read_msr", &[0xC001_0064])?, id.family)
        }
        _ => None,
    }
}

/// Read every logical CPU's core sensor (Intel without a package sensor): the thread is moved to
/// each CPU in turn and put back afterwards.
fn intel_hottest_core(m: &Module, tjmax: f32) -> Option<f32> {
    use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, GetProcessAffinityMask, SetThreadAffinityMask};
    let (mut process, mut system) = (0usize, 0usize);
    unsafe { GetProcessAffinityMask(GetCurrentProcess(), &mut process, &mut system) }.ok()?;
    let thread = unsafe { GetCurrentThread() };
    let mut hottest: Option<f32> = None;
    let mut old: Option<usize> = None;
    // Only the CPUs this process may run on (bit i = logical CPU i of its group).
    for cpu in (0..usize::BITS).filter(|i| process & (1usize << i) != 0) {
        let prev = unsafe { SetThreadAffinityMask(thread, 1usize << cpu) };
        if prev == 0 {
            continue;
        }
        old.get_or_insert(prev);
        if let Some(t) = m.one("ioctl_read_msr", &[0x19C]).and_then(|r| intel_temp(r, tjmax)) {
            hottest = Some(hottest.map_or(t, |h: f32| h.max(t)));
        }
    }
    if let Some(o) = old {
        unsafe { SetThreadAffinityMask(thread, o) };
    }
    hottest
}

fn read_driver(d: &Driver) -> Option<CpuTemp> {
    let plausible = |t: f32| (t.is_finite() && t > 0.0 && t < 150.0).then_some(t);
    match d {
        Driver::Zen { m, ccd_base, ccds, turin, offset } => {
            let _lock = PciLock::take()?;
            let tctl = zen_tctl(m.one("ioctl_read_smn", &[0x59800])? as u32);
            let mut sensors = Vec::new();
            for i in 0..*ccds {
                if let Some(t) = m.one("ioctl_read_smn", &[u64::from(ccd_base + i * 4)]).and_then(|r| zen_ccd(r as u32, *turin)) {
                    sensors.push((format!("CCD{}", i + 1), t));
                }
            }
            Some(CpuTemp {
                celsius: plausible(tctl + offset)?,
                source: CpuTempSource::PawnIo,
                sensors,
                tjmax: None,
            })
        }
        Driver::K10 { m, family, model, smu } => {
            let raw = if *smu {
                let _lock = PciLock::take()?;
                m.one("ioctl_read_smu", &[0xD820_0CA4])?
            } else {
                m.one("ioctl_read_miscctl", &[0, 0xA4])?
            };
            Some(CpuTemp {
                celsius: plausible(k10_temp(raw as u32, *family, *model))?,
                source: CpuTempSource::PawnIo,
                sensors: Vec::new(),
                tjmax: None,
            })
        }
        Driver::K8 { m, model } => {
            let _lock = PciLock::take()?;
            let mut sensors = Vec::new();
            for core in 0..2u64 {
                if let Some(t) = m.one("ioctl_get_thermtrip", &[0, core]).map(|r| k8_temp(r as u32, *model)).and_then(plausible) {
                    sensors.push((format!("Core {core}"), t));
                }
            }
            let hottest = sensors.iter().map(|s| s.1).reduce(f32::max)?;
            Some(CpuTemp { celsius: hottest, source: CpuTempSource::PawnIo, sensors, tjmax: None })
        }
        Driver::Intel { m, pkg, tjmax } => {
            let t = if *pkg {
                m.one("ioctl_read_msr", &[0x1B1]).and_then(|r| intel_temp(r, *tjmax))
            } else {
                None
            };
            let t = t.or_else(|| intel_hottest_core(m, *tjmax))?;
            Some(CpuTemp { celsius: plausible(t)?, source: CpuTempSource::PawnIo, sensors: Vec::new(), tjmax: Some(*tjmax) })
        }
    }
}

struct DriverSlot {
    driver: Option<Driver>,
    /// Reads in a row that failed; the driver is reopened after a few (service restarted).
    failures: u32,
    state: DriverState,
    tried: Option<Instant>,
}

static DRIVER: Mutex<DriverSlot> = Mutex::new(DriverSlot { driver: None, failures: 0, state: DriverState::NotInstalled, tried: None });

/// Reading through PawnIO; the driver is opened once and retried every 30 s when missing (so
/// installing PawnIO while WinBlast0 runs starts working without a restart).
fn read_pawnio() -> Option<CpuTemp> {
    let mut slot = DRIVER.lock().unwrap_or_else(|p| p.into_inner());
    if slot.driver.is_none() && slot.tried.is_none_or(|t| t.elapsed() >= Duration::from_secs(30)) {
        slot.tried = Some(Instant::now());
        match open_driver(&cpuid()) {
            Ok(d) => {
                slot.driver = Some(d);
                slot.state = DriverState::Ready;
            }
            Err(e) => slot.state = e,
        }
    }
    let r = read_driver(slot.driver.as_ref()?);
    if r.is_some() {
        slot.failures = 0;
    } else {
        slot.failures += 1;
        if slot.failures >= 10 {
            slot.driver = None;
            slot.failures = 0;
        }
    }
    r
}

/// Close the driver and try again at the next read (PawnIO was just installed or removed).
pub fn reset_driver() {
    let mut slot = DRIVER.lock().unwrap_or_else(|p| p.into_inner());
    slot.driver = None;
    slot.failures = 0;
    slot.tried = None;
}

/// State of the driver route (opens it if it was never tried).
pub fn driver_state() -> DriverState {
    let _ = read_pawnio();
    DRIVER.lock().unwrap_or_else(|p| p.into_inner()).state
}

// ── Sensor tools' shared memory ──────────────────────────────────────────────

/// A read-only view of a named file mapping, bounded by its real size.
struct View {
    h: windows::Win32::Foundation::HANDLE,
    addr: windows::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS,
    len: usize,
}

impl View {
    fn open(name: &str) -> Option<Self> {
        use windows::core::HSTRING;
        use windows::Win32::System::Memory::{MapViewOfFile, OpenFileMappingW, VirtualQuery, FILE_MAP_READ, MEMORY_BASIC_INFORMATION};
        let h = unsafe { OpenFileMappingW(FILE_MAP_READ.0, false, &HSTRING::from(name)) }.ok()?;
        let addr = unsafe { MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0) };
        let mut v = View { h, addr, len: 0 };
        if addr.Value.is_null() {
            return None;
        }
        let mut info = MEMORY_BASIC_INFORMATION::default();
        let n = unsafe { VirtualQuery(Some(addr.Value), &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) };
        if n == 0 {
            return None;
        }
        v.len = info.RegionSize;
        Some(v)
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: the view is mapped for `len` bytes (VirtualQuery) and lives as long as `self`.
        unsafe { std::slice::from_raw_parts(self.addr.Value as *const u8, self.len) }
    }
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            if !self.addr.Value.is_null() {
                let _ = windows::Win32::System::Memory::UnmapViewOfFile(self.addr);
            }
            let _ = windows::Win32::Foundation::CloseHandle(self.h);
        }
    }
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn f32_at(b: &[u8], at: usize) -> Option<f32> {
    Some(f32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn f64_at(b: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// A NUL-terminated ANSI string; bytes that are not UTF-8 (e.g. "°" in code page 1252) never make
/// the whole reading fail.
fn cstr_at(b: &[u8], at: usize, max: usize) -> Option<String> {
    let s = b.get(at..at + max)?;
    let n = s.iter().position(|&c| c == 0).unwrap_or(max);
    Some(String::from_utf8_lossy(&s[..n]).into_owned())
}

/// HWiNFO "Shared Memory Support" (`Global\HWiNFO_SENS_SM2`, packed structs).
pub fn parse_hwinfo(b: &[u8]) -> Option<f32> {
    const SIG_ACTIVE: u32 = 0x5369_5748; // "HWiS"
    if u32_at(b, 0)? != SIG_ACTIVE {
        return None;
    }
    let (off, size, n) = (u32_at(b, 32)? as usize, u32_at(b, 36)? as usize, u32_at(b, 40)? as usize);
    if size < 292 || n > 20_000 {
        return None;
    }
    let mut temps = Vec::new();
    for i in 0..n {
        let e = off.checked_add(i.checked_mul(size)?)?;
        if u32_at(b, e)? != 1 {
            continue; // 1 = SENSOR_TYPE_TEMP
        }
        let label = cstr_at(b, e + 12, 128)?;
        let value = f64_at(b, e + 284)? as f32;
        temps.push((label, value));
    }
    pick_cpu_label(temps.iter().map(|(l, v)| (l.as_str(), *v)))
}

fn read_hwinfo() -> Option<f32> {
    let v = View::open("Global\\HWiNFO_SENS_SM2")?;
    parse_hwinfo(v.bytes())
}

/// Core Temp (`CoreTempMappingObject`, CORE_TEMP_SHARED_DATA).
pub fn parse_core_temp(b: &[u8]) -> Option<f32> {
    let cores = u32_at(b, 1536)? as usize;
    let cpus = u32_at(b, 1540)? as usize;
    let n = cores.checked_mul(cpus)?.min(256);
    if n == 0 {
        return None;
    }
    let temps: Vec<f32> = (0..n).map(|i| f32_at(b, 1544 + i * 4)).collect::<Option<_>>()?;
    let tjmax: Vec<u32> = (0..cpus.min(128)).map(|i| u32_at(b, 1024 + i * 4)).collect::<Option<_>>()?;
    let fahrenheit = *b.get(2684)? != 0;
    let delta = *b.get(2685)? != 0;
    core_temp_max(&temps, &tjmax, cores, delta, fahrenheit)
}

fn read_core_temp() -> Option<f32> {
    let v = View::open("CoreTempMappingObject")?;
    parse_core_temp(v.bytes())
}

fn read_aida() -> Option<f32> {
    let v = View::open("AIDA64_SensorValues")?;
    let b = v.bytes();
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    parse_aida(&String::from_utf8_lossy(&b[..n]))
}

/// LibreHardwareMonitor / OpenHardwareMonitor publish their sensors over WMI while running.
fn read_lhm_wmi() -> Option<f32> {
    for ns in ["root\\LibreHardwareMonitor", "root\\OpenHardwareMonitor"] {
        let Some(wmi) = crate::hardware::wmi_lite::Wmi::connect(ns) else { continue };
        let Some(rows) = wmi.query("SELECT Name, Value, Parent FROM Sensor WHERE SensorType='Temperature'", &["Name", "Value", "Parent"]) else {
            continue;
        };
        let cpu: Vec<(String, f32)> = rows
            .into_iter()
            .filter(|r| r.get(2).and_then(|p| p.as_deref()).is_some_and(|p| p.to_ascii_lowercase().contains("cpu")))
            .filter_map(|r| Some((r.first()?.clone()?, r.get(1)?.as_deref()?.replace(',', ".").parse().ok()?)))
            .collect();
        if let Some(t) = pick_cpu_label(cpu.iter().map(|(n, v)| (n.as_str(), *v))) {
            return Some(t);
        }
    }
    None
}

fn reading(celsius: f32, source: CpuTempSource) -> CpuTemp {
    CpuTemp { celsius, source, sensors: Vec::new(), tjmax: None }
}

/// The best CPU temperature from a real sensor, or `None` (then only the ACPI zone is left).
/// Sources are tried in the order of this PC's plan ([`super::sensor_engine::plan`]).
pub fn read() -> Option<CpuTemp> {
    read_in(&super::sensor_engine::plan().cpu)
}

/// The first source in `order` that answers (the ACPI zone is read by the caller).
pub fn read_in(order: &[CpuTempSource]) -> Option<CpuTemp> {
    order.iter().find_map(|&s| read_source(s))
}

fn read_source(s: CpuTempSource) -> Option<CpuTemp> {
    match s {
        CpuTempSource::PawnIo => read_pawnio(),
        CpuTempSource::HwInfo => read_hwinfo().map(|t| reading(t, s)),
        CpuTempSource::CoreTemp => read_core_temp().map(|t| reading(t, s)),
        CpuTempSource::Aida64 => read_aida().map(|t| reading(t, s)),
        CpuTempSource::LibreHardwareMonitor => {
            // WMI is slow: asked at most every 5 s and the answer reused in between.
            static LHM: Mutex<Option<(Instant, Option<f32>)>> = Mutex::new(None);
            let mut last = LHM.lock().unwrap_or_else(|p| p.into_inner());
            let value = match *last {
                Some((at, v)) if at.elapsed() < Duration::from_secs(5) => v,
                _ => {
                    let v = read_lhm_wmi();
                    *last = Some((Instant::now(), v));
                    v
                }
            };
            value.map(|t| reading(t, s))
        }
        CpuTempSource::AcpiZone => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nominal_clock_from_processor_registers() {
        // Core i7-2600 (Sandy Bridge, ratio 34): 3.4 GHz.
        assert_eq!(intel_nominal_mhz(34 << 8, intel_bus_khz(6, 0x2A).unwrap()), Some(3400));
        // Core i7-920 (Nehalem, ratio 20 × 133.33): 2.67 GHz.
        assert_eq!(intel_nominal_mhz(20 << 8, intel_bus_khz(6, 0x1A).unwrap()), Some(2667));
        assert_eq!(intel_bus_khz(6, 0x17), None, "Core 2 has no MSR_PLATFORM_INFO");
        assert_eq!(intel_bus_khz(6, 0x37), None, "Silvermont bus clock is not fixed");
        assert_eq!(intel_bus_khz(15, 0x02), None, "Pentium 4");
        assert_eq!(intel_nominal_mhz(0, 100_000), None);
        // Ryzen 7 1700: FID 0x88, DfsId 8 → 3400 MHz.
        let zen = (1u64 << 63) | (8 << 8) | 0x88;
        assert_eq!(amd_p0_mhz(zen, 0x17), Some(3400));
        assert_eq!(amd_p0_mhz(zen & !(1 << 63), 0x17), None, "disabled P-state");
        // Phenom II X4 955 (Fam10h): FID 0x0E, DID 0 → 3000 MHz.
        assert_eq!(amd_p0_mhz((1u64 << 63) | 0x0E, 0x10), Some(3000));
        // FX-8350 (Fam15h): FID 0x18, DID 0 → 4000 MHz.
        assert_eq!(amd_p0_mhz((1u64 << 63) | 0x18, 0x15), Some(4000));
        // Zen 5: FID 0x2D0 × 5 → 3600 MHz.
        assert_eq!(amd_p0_mhz((1u64 << 63) | 0x2D0, 0x1A), Some(3600));
        assert_eq!(amd_p0_mhz(1u64 << 63, 0x14), None, "Bobcat encoding not known");
    }

    #[test]
    fn zen_tctl_decodes_both_ranges() {
        // 45.0 °C: 45 / 0.125 = 360 << 21.
        assert_eq!(zen_tctl(360 << 21), 45.0);
        // Range select: raw 94.0 °C − 49 = 45.0 °C.
        assert_eq!(zen_tctl((752 << 21) | 0x8_0000), 45.0);
        assert_eq!(zen_tctl((752 << 21) | 0x3_0000), 45.0);
    }

    #[test]
    fn zen_ccd_needs_a_value_and_turin_its_valid_bit() {
        // (52 + 305) * 8 = 2856 = 0xB28.
        assert_eq!(zen_ccd(0xB28, false), Some(52.0));
        assert_eq!(zen_ccd(0, false), None);
        assert_eq!(zen_ccd(0x328, true), None);
        assert_eq!(zen_ccd(0xB28, true), Some(52.0));
        // Below zero or absurdly hot = not a sensor.
        assert_eq!(zen_ccd(0x100, false), None);
    }

    #[test]
    fn tdie_offsets_only_for_first_zen_parts() {
        assert_eq!(zen_tdie_offset("AMD Ryzen 7 1700X Eight-Core Processor"), -20.0);
        assert_eq!(zen_tdie_offset("AMD Ryzen 7 2700X Eight-Core Processor"), -10.0);
        assert_eq!(zen_tdie_offset("AMD Ryzen Threadripper 2950X 16-Core Processor"), -27.0);
        assert_eq!(zen_tdie_offset("AMD Ryzen 5 7600 6-Core Processor"), 0.0);
    }

    #[test]
    fn k10_and_k8_decoding() {
        assert_eq!(k10_temp(400 << 21, 0x10, 0x04), 50.0);
        assert_eq!(k10_temp((792 << 21) | 0x3_0000, 0x16, 0x30), 50.0);
        // 15h model 0x: the two low bits are dropped.
        assert_eq!(k10_temp(403 << 21, 0x15, 0x02), 50.0);
        assert_eq!(k8_temp(99 << 16, 0x4B), 50.0);
        assert_eq!(k8_temp(78 << 16, 0x6B), 50.0);
    }

    #[test]
    fn intel_decoding() {
        assert_eq!(intel_tjmax(100 << 16), Some(100.0));
        assert_eq!(intel_tjmax(0), None);
        assert_eq!(intel_temp(0x8000_0000 | (35 << 16), 100.0), Some(65.0));
        assert_eq!(intel_temp(35 << 16, 100.0), None);
    }

    #[test]
    fn aida_text_prefers_the_package() {
        let s = "<sys><id>SCPUCLK</id><value>4700</value></sys><temp><id>TCPU</id><label>CPU</label><value>48</value></temp><temp><id>TCPUPKG</id><label>CPU Package</label><value>55</value></temp>";
        assert_eq!(parse_aida(s), Some(55.0));
        assert_eq!(parse_aida("<temp><id>TGPU1</id><value>40</value></temp>"), None);
    }

    #[test]
    fn labels_pick_the_cpu_sensor_by_priority() {
        let r = [("GPU Temperature", 60.0), ("Core Max", 70.0), ("CPU (Tctl/Tdie)", 66.0)];
        assert_eq!(pick_cpu_label(r), Some(66.0));
        assert_eq!(pick_cpu_label([("Motherboard", 30.0)]), None);
        assert_eq!(pick_cpu_label([("CPU Package", f32::NAN)]), None);
    }

    #[test]
    fn core_temp_handles_delta_and_fahrenheit() {
        assert_eq!(core_temp_max(&[40.0, 55.0], &[100], 2, false, false), Some(55.0));
        assert_eq!(core_temp_max(&[40.0, 30.0], &[100], 2, true, false), Some(70.0));
        assert_eq!(core_temp_max(&[122.0], &[100], 1, false, true), Some(50.0));
        // Delta mode without a TjMax for that CPU: no reading at all.
        assert_eq!(core_temp_max(&[40.0], &[], 1, true, false), None);
        assert_eq!(core_temp_max(&[40.0], &[0], 1, true, false), None);
    }

    fn hwinfo_blob(readings: &[(u32, &str, f64)]) -> Vec<u8> {
        let size = 316usize;
        let off = 64usize;
        let mut b = vec![0u8; off + size * readings.len()];
        b[0..4].copy_from_slice(&0x5369_5748u32.to_le_bytes());
        b[32..36].copy_from_slice(&(off as u32).to_le_bytes());
        b[36..40].copy_from_slice(&(size as u32).to_le_bytes());
        b[40..44].copy_from_slice(&(readings.len() as u32).to_le_bytes());
        for (i, (kind, label, v)) in readings.iter().enumerate() {
            let e = off + i * size;
            b[e..e + 4].copy_from_slice(&kind.to_le_bytes());
            b[e + 12..e + 12 + label.len()].copy_from_slice(label.as_bytes());
            b[e + 284..e + 292].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    #[test]
    fn hwinfo_layout_is_read_within_bounds() {
        let b = hwinfo_blob(&[(1, "GPU Temperature", 61.0), (2, "CPU Package", 3.0), (1, "CPU Package", 58.5)]);
        assert_eq!(parse_hwinfo(&b), Some(58.5));
        // Truncated or inactive memory never panics.
        assert_eq!(parse_hwinfo(&b[..100]), None);
        let mut dead = b.clone();
        dead[0..4].copy_from_slice(b"DEAD");
        assert_eq!(parse_hwinfo(&dead), None);
    }

    #[test]
    fn core_temp_layout() {
        let mut b = vec![0u8; 2700];
        b[1024..1028].copy_from_slice(&95u32.to_le_bytes());
        b[1536..1540].copy_from_slice(&2u32.to_le_bytes());
        b[1540..1544].copy_from_slice(&1u32.to_le_bytes());
        b[1544..1548].copy_from_slice(&47.0f32.to_le_bytes());
        b[1548..1552].copy_from_slice(&52.0f32.to_le_bytes());
        assert_eq!(parse_core_temp(&b), Some(52.0));
        assert_eq!(parse_core_temp(&b[..1600]), None);
    }

    /// Manual check on real hardware: `cargo test --lib cpu_temp::tests::probe -- --ignored --nocapture`
    /// (elevated, so PawnIO can be opened).
    #[test]
    #[ignore]
    fn probe() {
        println!("cpu: {:?}", cpuid());
        println!("pawnio installed: {}", pawnio_installed());
        println!("driver: {:?}", driver_state());
        for _ in 0..5 {
            println!("reading: {:?}", read());
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    #[test]
    fn reading_never_panics() {
        let _ = read();
        let _ = driver_state();
        let id = cpuid();
        assert!(!id.vendor.is_empty());
    }
}
