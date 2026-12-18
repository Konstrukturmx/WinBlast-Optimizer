//! NVIDIA driver library (nvml.dll), loaded from System32 at run time. No child processes.
//!
//! Reading works without elevation. Setting the power limit or the fan needs an elevated process.

use std::ffi::c_void;
use std::sync::OnceLock;

use crate::core::error::{Result, WinBlastError};
use serde::{Deserialize, Serialize};

/// NVIDIA board power limits in watts as reported by the driver.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GpuPowerLimits {
    pub min_w: f32,
    pub default_w: f32,
    pub max_w: f32,
    pub current_w: f32,
}

type Dev = *mut c_void;
type Rc = i32;

/// nvmlFanSpeedInfo_t, version 1.
#[repr(C)]
struct FanSpeedInfo {
    version: u32,
    fan: u32,
    speed: u32,
}

struct Lib(windows::Win32::Foundation::HMODULE);
// SAFETY: a module handle is a process-wide address; NVML itself is thread safe.
unsafe impl Send for Lib {}
unsafe impl Sync for Lib {}

fn err(what: &str, rc: Rc) -> WinBlastError {
    WinBlastError::Hardware(match rc {
        3 => format!("{what}: the graphics driver does not allow this"),
        4 => format!("{what}: needs administrator rights"),
        _ => format!("{what}: NVIDIA driver error {rc}"),
    })
}

fn lib() -> Option<&'static Lib> {
    static L: OnceLock<Option<Lib>> = OnceLock::new();
    L.get_or_init(|| {
        use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
        let m = unsafe { LoadLibraryExW(windows::core::w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
        let l = Lib(m);
        let init: unsafe extern "C" fn() -> Rc = l.get(b"nvmlInit_v2\0")?;
        (unsafe { init() } == 0).then_some(l)
    })
    .as_ref()
}

impl Lib {
    /// Export as function pointer type `F`.
    fn get<F: Copy>(&self, name: &'static [u8]) -> Option<F> {
        use windows::Win32::System::LibraryLoader::GetProcAddress;
        assert_eq!(name.last(), Some(&0));
        assert_eq!(std::mem::size_of::<F>(), std::mem::size_of::<usize>());
        let p = unsafe { GetProcAddress(self.0, windows::core::PCSTR(name.as_ptr())) }?;
        // SAFETY: the callers name the documented NVML signature; the size is checked above.
        Some(unsafe { std::mem::transmute_copy::<unsafe extern "system" fn() -> isize, F>(&p) })
    }

    fn device(&self, index: u32) -> Option<Dev> {
        let f: unsafe extern "C" fn(u32, *mut Dev) -> Rc = self.get(b"nvmlDeviceGetHandleByIndex_v2\0")?;
        let mut d: Dev = std::ptr::null_mut();
        (unsafe { f(index, &mut d) } == 0 && !d.is_null()).then_some(d)
    }

    fn u32_of(&self, name: &'static [u8], d: Dev) -> Option<u32> {
        let f: unsafe extern "C" fn(Dev, *mut u32) -> Rc = self.get(name)?;
        let mut v = 0u32;
        (unsafe { f(d, &mut v) } == 0).then_some(v)
    }

    fn fan_pct(&self, d: Dev, fan: u32) -> Option<u32> {
        let f: unsafe extern "C" fn(Dev, u32, *mut u32) -> Rc = self.get(b"nvmlDeviceGetFanSpeed_v2\0")?;
        let mut v = 0u32;
        (unsafe { f(d, fan, &mut v) } == 0).then_some(v)
    }

    /// Only newer drivers have this export.
    fn fan_rpm(&self, d: Dev, fan: u32) -> Option<u32> {
        let f: unsafe extern "C" fn(Dev, *mut FanSpeedInfo) -> Rc = self.get(b"nvmlDeviceGetFanSpeedRPM\0")?;
        let size = std::mem::size_of::<FanSpeedInfo>() as u32;
        let mut i = FanSpeedInfo { version: size | (1 << 24), fan, speed: 0 };
        (unsafe { f(d, &mut i) } == 0).then_some(i.speed)
    }

    /// 0 = automatic, 1 = manual.
    fn fan_policy(&self, d: Dev) -> Option<u32> {
        let f: unsafe extern "C" fn(Dev, u32, *mut u32) -> Rc = self.get(b"nvmlDeviceGetFanControlPolicy_v2\0")?;
        let mut v = 0u32;
        (unsafe { f(d, 0, &mut v) } == 0).then_some(v)
    }

    fn fan_count(&self, d: Dev) -> u32 {
        self.u32_of(b"nvmlDeviceGetNumFans\0", d).unwrap_or(0).min(8)
    }

    fn name(&self, d: Dev) -> Option<String> {
        let f: unsafe extern "C" fn(Dev, *mut u8, u32) -> Rc = self.get(b"nvmlDeviceGetName\0")?;
        let mut buf = [0u8; 96];
        if unsafe { f(d, buf.as_mut_ptr(), buf.len() as u32) } != 0 {
            return None;
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        Some(String::from_utf8_lossy(&buf[..end]).into_owned())
    }
}

/// One fan of a graphics card as the driver reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fan {
    pub pct: Option<u32>,
    pub rpm: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gpu {
    pub name: String,
    pub temp_c: Option<f32>,
    /// `None` = the driver does not report it.
    pub thermal_throttling: Option<bool>,
    pub fans: Vec<Fan>,
}

/// Every NVIDIA card; empty without an NVIDIA driver.
pub fn gpus() -> Vec<Gpu> {
    let Some(l) = lib() else { return Vec::new() };
    let count = l
        .get::<unsafe extern "C" fn(*mut u32) -> Rc>(b"nvmlDeviceGetCount_v2\0")
        .and_then(|f| {
            let mut n = 0u32;
            (unsafe { f(&mut n) } == 0).then_some(n.min(16))
        })
        .unwrap_or(0);
    (0..count)
        .filter_map(|i| l.device(i))
        .map(|d| Gpu {
            name: l.name(d).unwrap_or_else(|| "NVIDIA".into()),
            temp_c: l
                .get::<unsafe extern "C" fn(Dev, i32, *mut u32) -> Rc>(b"nvmlDeviceGetTemperature\0")
                .and_then(|f| {
                    let mut v = 0u32;
                    (unsafe { f(d, 0, &mut v) } == 0 && v > 0 && v < 130).then_some(v as f32)
                }),
            thermal_throttling: l
                .get::<unsafe extern "C" fn(Dev, *mut u64) -> Rc>(b"nvmlDeviceGetCurrentClocksThrottleReasons\0")
                .and_then(|f| {
                    let mut v = 0u64;
                    // 0x20 = software thermal, 0x40 = hardware thermal slowdown.
                    (unsafe { f(d, &mut v) } == 0).then_some(v & 0x60 != 0)
                }),
            fans: (0..l.fan_count(d)).map(|f| Fan { pct: l.fan_pct(d, f), rpm: l.fan_rpm(d, f) }).collect(),
        })
        .collect()
}

/// Graphics clock of the first NVIDIA card as its driver reports it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NvClock {
    pub mhz: u32,
    /// Highest graphics clock the card allows (`None` = not reported).
    pub max_mhz: Option<u32>,
    /// The driver slows the clock because of heat or a hardware limit (`None` = not reported).
    pub throttled: Option<bool>,
}

/// Throttle reasons that mean heat or a hardware brake: hardware slowdown (0x8), software thermal
/// slowdown (0x20), hardware thermal slowdown (0x40), hardware power brake (0x80). Power capping
/// (0x4) is left out: the Cool and Silent modes set a lower power limit on purpose.
pub const THROTTLE_HEAT_MASK: u64 = 0x8 | 0x20 | 0x40 | 0x80;

/// Current graphics clock of the first NVIDIA card; `None` without an NVIDIA driver.
pub fn graphics_clock() -> Option<NvClock> {
    const NVML_CLOCK_GRAPHICS: u32 = 0;
    let l = lib()?;
    let d = l.device(0)?;
    let clock = |name: &'static [u8]| {
        let f: unsafe extern "C" fn(Dev, u32, *mut u32) -> Rc = l.get(name)?;
        let mut v = 0u32;
        (unsafe { f(d, NVML_CLOCK_GRAPHICS, &mut v) } == 0 && v > 0 && v < 10_000).then_some(v)
    };
    let mhz = clock(b"nvmlDeviceGetClockInfo\0")?;
    let throttled = l
        .get::<unsafe extern "C" fn(Dev, *mut u64) -> Rc>(b"nvmlDeviceGetCurrentClocksThrottleReasons\0")
        .and_then(|f| {
            let mut v = 0u64;
            (unsafe { f(d, &mut v) } == 0).then_some(v & THROTTLE_HEAT_MASK != 0)
        });
    Some(NvClock { mhz, max_mhz: clock(b"nvmlDeviceGetMaxClockInfo\0"), throttled })
}

fn first() -> Result<(&'static Lib, Dev)> {
    let l = lib().ok_or_else(|| WinBlastError::Hardware("no NVIDIA driver on this PC".into()))?;
    let d = l.device(0).ok_or_else(|| WinBlastError::Hardware("no NVIDIA graphics card on this PC".into()))?;
    Ok((l, d))
}

/// Whether an NVIDIA driver and card are present.
pub fn available() -> bool {
    first().is_ok()
}

/// Power limits of the first card in watts.
pub fn power_limits() -> Result<GpuPowerLimits> {
    let (l, d) = first()?;
    let no = || WinBlastError::Hardware("This GPU does not allow changing its power limit".into());
    let current = l.u32_of(b"nvmlDeviceGetPowerManagementLimit\0", d).ok_or_else(no)?;
    let default = l.u32_of(b"nvmlDeviceGetPowerManagementDefaultLimit\0", d).ok_or_else(no)?;
    let f: unsafe extern "C" fn(Dev, *mut u32, *mut u32) -> Rc =
        l.get(b"nvmlDeviceGetPowerManagementLimitConstraints\0").ok_or_else(no)?;
    let (mut min, mut max) = (0u32, 0u32);
    if unsafe { f(d, &mut min, &mut max) } != 0 || min == 0 || max < min || default == 0 {
        return Err(no());
    }
    let w = |mw: u32| mw as f32 / 1000.0;
    Ok(GpuPowerLimits { min_w: w(min), default_w: w(default), max_w: w(max), current_w: w(current) })
}

/// Set the power limit of the first card; takes effect at once.
pub fn set_power_limit(watts: u32) -> Result<()> {
    let (l, d) = first()?;
    let f: unsafe extern "C" fn(Dev, u32) -> Rc = l
        .get(b"nvmlDeviceSetPowerManagementLimit\0")
        .ok_or_else(|| WinBlastError::Hardware("This driver cannot set the power limit".into()))?;
    // Rounding to whole watts must not leave the allowed range.
    let limits = power_limits()?;
    let mw = (watts as f32 * 1000.0).clamp(limits.min_w * 1000.0, limits.max_w * 1000.0) as u32;
    match unsafe { f(d, mw) } {
        0 => Ok(()),
        rc => Err(err("Power limit", rc)),
    }
}

/// Fan control of the first card: `Some(None)` = automatic, `Some(Some(pct))` = fixed speed,
/// `None` = this card or driver does not offer fan control.
pub fn fan_control() -> Option<Option<u32>> {
    let (l, d) = first().ok()?;
    if l.fan_count(d) == 0 {
        return None;
    }
    l.get::<unsafe extern "C" fn(Dev, u32, u32) -> Rc>(b"nvmlDeviceSetFanSpeed_v2\0")?;
    l.get::<unsafe extern "C" fn(Dev, u32) -> Rc>(b"nvmlDeviceSetDefaultFanSpeed_v2\0")?;
    match l.fan_policy(d)? {
        0 => Some(None),
        _ => {
            let f: unsafe extern "C" fn(Dev, u32, *mut u32) -> Rc = l.get(b"nvmlDeviceGetTargetFanSpeed\0")?;
            let mut v = 0u32;
            (unsafe { f(d, 0, &mut v) } == 0).then_some(Some(v.min(100)))
        }
    }
}

/// Fixed fan speed for every fan of the first card, or back to the card's own curve (`None`).
pub fn set_fan(pct: Option<u32>) -> Result<()> {
    let (l, d) = first()?;
    let no = || WinBlastError::Hardware("This driver cannot set the fan speed".into());
    let mut failed = None;
    for fan in 0..l.fan_count(d) {
        let rc = match pct {
            Some(p) => {
                let f: unsafe extern "C" fn(Dev, u32, u32) -> Rc =
                    l.get(b"nvmlDeviceSetFanSpeed_v2\0").ok_or_else(no)?;
                unsafe { f(d, fan, p.min(100)) }
            }
            None => {
                let f: unsafe extern "C" fn(Dev, u32) -> Rc =
                    l.get(b"nvmlDeviceSetDefaultFanSpeed_v2\0").ok_or_else(no)?;
                unsafe { f(d, fan) }
            }
        };
        if rc != 0 {
            failed = Some(rc);
        }
    }
    match failed {
        None => Ok(()),
        Some(rc) => {
            // Never leave some fans fixed and others automatic.
            if pct.is_some() {
                let _ = set_fan(None);
            }
            Err(err("Fan speed", rc))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads only. Without an NVIDIA driver everything reports "not available".
    #[test]
    fn graphics_clock_is_plausible_or_absent() {
        if let Some(c) = graphics_clock() {
            println!("{c:?}");
            assert!(c.mhz > 0 && c.mhz < 10_000);
            assert!(c.max_mhz.is_none_or(|m| m > 0));
        }
    }

    #[test]
    fn reading_is_plausible_or_absent() {
        for g in gpus() {
            assert!(!g.name.is_empty());
            for f in &g.fans {
                // Some drivers report a little above 100 % of the rated speed.
                assert!(f.pct.is_none_or(|p| p <= 200), "{f:?}");
                assert!(f.rpm.is_none_or(|r| r < 20_000), "{f:?}");
            }
            println!("{g:?}");
        }
        if let Ok(l) = power_limits() {
            assert!(l.min_w > 0.0 && l.max_w >= l.min_w);
            println!("{l:?}");
        }
        println!("fan control: {:?}", fan_control());
        if !available() {
            assert!(gpus().is_empty());
            assert!(power_limits().is_err());
            assert!(fan_control().is_none());
        }
    }
}
