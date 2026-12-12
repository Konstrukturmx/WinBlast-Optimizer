//! Graphics card sensors from the vendors' own driver libraries.
//!
//! AMD: ADL (atiadlxx.dll). Intel: Graphics Control Library (ControlLib.dll). NVIDIA: NVML (nvml.dll).
//! Each library is loaded from System32 only, at run time. No child processes, no bundled DLLs.
//! A sensor the driver does not report, or reports as 0 or out of range, stays `None`. Nothing is estimated.

use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::HMODULE;

pub use crate::hardware::gpu::GpuVendor;

/// Readings of one graphics card.
#[derive(Debug, Clone, PartialEq)]
pub struct GpuSensors {
    pub name: String,
    pub vendor: GpuVendor,
    /// "AMD ADL", "Intel IGCL" or "NVIDIA NVML".
    pub source: &'static str,
    /// Edge or core temperature in °C.
    pub edge_c: Option<f32>,
    /// Hottest point of the chip (junction) in °C.
    pub hotspot_c: Option<f32>,
    /// Video memory temperature in °C.
    pub memory_c: Option<f32>,
    /// First fan, revolutions per minute.
    pub fan_rpm: Option<u32>,
    /// First fan, percent of its maximum speed.
    pub fan_pct: Option<f32>,
    /// Power draw in watts.
    pub power_w: Option<f32>,
}

impl GpuSensors {
    fn empty(name: String, vendor: GpuVendor, source: &'static str) -> Self {
        Self {
            name,
            vendor,
            source,
            edge_c: None,
            hotspot_c: None,
            memory_c: None,
            fan_rpm: None,
            fan_pct: None,
            power_w: None,
        }
    }
}

/// Every graphics card any vendor library reports. Empty when no vendor library is present.
pub fn read() -> Vec<GpuSensors> {
    let mut out = nvidia::read();
    out.extend(amd::read());
    out.extend(intel::read());
    out
}

// ---------- Plausibility checks shared by all vendors ----------

/// Temperatures outside 1..=125 °C are not real readings.
fn temp_c(v: f64) -> Option<f32> {
    (v.is_finite() && (1.0..=125.0).contains(&v)).then_some(v as f32)
}

/// A fan at 0 rpm, or above 10 000 rpm, is not reported.
fn fan_rpm(v: i64) -> Option<u32> {
    (1..=10_000).contains(&v).then_some(v as u32)
}

/// Fan speed in percent; 0 and values above 100 are not reported.
fn fan_pct(v: f64) -> Option<f32> {
    (v.is_finite() && v > 0.0 && v <= 100.0).then_some(v as f32)
}

/// Power draw in watts; zero, negative and absurd values are not reported.
fn power_w(v: f64) -> Option<f32> {
    (v.is_finite() && v > 0.0 && v <= 2000.0).then_some(v as f32)
}

/// Text up to the first NUL.
fn c_str(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).trim().to_string()
}

// ---------- Library loading ----------

/// A DLL loaded from System32. Freed on drop.
struct Module(HMODULE);

impl Module {
    fn load(name: PCWSTR) -> Option<Self> {
        use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
        // SAFETY: `name` is a NUL-terminated wide string; System32 only, so no DLL planting.
        unsafe { LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok().map(Self)
    }

    /// Export as function pointer type `F`.
    fn get<F: Copy>(&self, name: &'static [u8]) -> Option<F> {
        use windows::Win32::System::LibraryLoader::GetProcAddress;
        assert_eq!(name.last(), Some(&0));
        assert_eq!(std::mem::size_of::<F>(), std::mem::size_of::<usize>());
        // SAFETY: the module handle is valid while `self` lives; the name is NUL-terminated.
        let p = unsafe { GetProcAddress(self.0, PCSTR(name.as_ptr())) }?;
        // SAFETY: the callers name the documented signature; the size is checked above.
        Some(unsafe { std::mem::transmute_copy::<unsafe extern "system" fn() -> isize, F>(&p) })
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        // SAFETY: the handle came from LoadLibraryExW and is freed once.
        let _ = unsafe { windows::Win32::Foundation::FreeLibrary(self.0) };
    }
}

/// How long a failed load waits before the next try.
const RETRY: Duration = Duration::from_secs(30);

/// A library kept for the life of the process once it loads. A failed load is tried again later.
struct Slot<T> {
    ready: OnceLock<T>,
    last_try: Mutex<Option<Instant>>,
}

impl<T> Slot<T> {
    const fn new() -> Self {
        Self { ready: OnceLock::new(), last_try: Mutex::new(None) }
    }

    fn get_or_try(&self, init: impl FnOnce() -> Option<T>) -> Option<&T> {
        if let Some(v) = self.ready.get() {
            return Some(v);
        }
        let mut last = self.last_try.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = self.ready.get() {
            return Some(v);
        }
        if last.is_some_and(|t| t.elapsed() < RETRY) {
            return None;
        }
        *last = Some(Instant::now());
        let v = init()?;
        // Only one caller gets here at a time, because of the lock above.
        let _ = self.ready.set(v);
        self.ready.get()
    }
}

// ---------- AMD: ADL ----------

mod amd {
    use super::*;

    const ADL_OK: i32 = 0;
    const ADL_MAX_PATH: usize = 256;
    const ADL_PMLOG_MAX_SENSORS: usize = 256;
    const AMD_VENDOR_ID: i32 = 0x1002;

    // ADL_PMLOG_SENSORS values from adl_defines.h.
    pub(super) const PMLOG_TEMPERATURE_EDGE: usize = 8;
    pub(super) const PMLOG_TEMPERATURE_MEM: usize = 9;
    pub(super) const PMLOG_FAN_RPM: usize = 14;
    pub(super) const PMLOG_FAN_PERCENTAGE: usize = 15;
    pub(super) const PMLOG_ASIC_POWER: usize = 23;
    pub(super) const PMLOG_TEMPERATURE_HOTSPOT: usize = 27;
    pub(super) const PMLOG_TEMPERATURE_GFX: usize = 28;
    pub(super) const PMLOG_TEMPERATURE_HOTSPOT_GCD: usize = 50;
    pub(super) const PMLOG_BOARD_POWER: usize = 73;

    // OverdriveN temperature types (not in the SDK headers; LibreHardwareMonitor's values).
    const ODN_TEMP_EDGE: i32 = 1;
    const ODN_TEMP_MEM: i32 = 2;
    const ODN_TEMP_HOTSPOT: i32 = 7;

    /// AdapterInfo from adl_structures.h, Windows layout.
    #[repr(C)]
    pub(super) struct AdapterInfo {
        pub i_size: i32,
        pub i_adapter_index: i32,
        pub str_udid: [u8; ADL_MAX_PATH],
        pub i_bus_number: i32,
        pub i_device_number: i32,
        pub i_function_number: i32,
        pub i_vendor_id: i32,
        pub str_adapter_name: [u8; ADL_MAX_PATH],
        pub str_display_name: [u8; ADL_MAX_PATH],
        pub i_present: i32,
        pub i_exist: i32,
        pub str_driver_path: [u8; ADL_MAX_PATH],
        pub str_driver_path_ext: [u8; ADL_MAX_PATH],
        pub str_pnp_string: [u8; ADL_MAX_PATH],
        pub i_os_display_index: i32,
    }

    /// ADLSingleSensorData.
    #[repr(C)]
    #[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
    pub(super) struct SingleSensor {
        pub supported: i32,
        pub value: i32,
    }

    /// ADLPMLogDataOutput.
    #[repr(C)]
    pub(super) struct PmLogDataOutput {
        pub size: i32,
        pub sensors: [SingleSensor; ADL_PMLOG_MAX_SENSORS],
    }

    /// ADLTemperature.
    #[repr(C)]
    pub(super) struct AdlTemperature {
        pub i_size: i32,
        pub i_temperature: i32,
    }

    /// The parts of an ADL adapter entry that pick the cards.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(super) struct AdapterRow {
        pub index: i32,
        pub bus: i32,
        pub device: i32,
        pub vendor: i32,
        pub present: bool,
        pub active: bool,
        pub has_udid: bool,
        pub name: String,
    }

    /// ADL lists one card under several indexes. Keep AMD cards that are present or active,
    /// one entry per PCI bus and device, preferring an active index.
    pub(super) fn pick_adapters(rows: &[AdapterRow]) -> Vec<AdapterRow> {
        let mut out: Vec<AdapterRow> = Vec::new();
        for r in rows.iter().filter(|r| r.vendor == AMD_VENDOR_ID && r.has_udid && (r.present || r.active)) {
            match out.iter_mut().find(|o| o.bus == r.bus && o.device == r.device) {
                Some(o) if !o.active && r.active => *o = r.clone(),
                Some(_) => {}
                None => out.push(r.clone()),
            }
        }
        out
    }

    /// Readings from an Overdrive 8 PMLog block.
    #[derive(Debug, Default, Clone, PartialEq)]
    pub(super) struct PmLog {
        pub edge_c: Option<f32>,
        pub hotspot_c: Option<f32>,
        pub memory_c: Option<f32>,
        pub fan_rpm: Option<u32>,
        pub fan_pct: Option<f32>,
        pub power_w: Option<f32>,
    }

    /// Temperatures are whole °C, fan in rpm and percent, power in watts.
    pub(super) fn decode_pmlog(s: &[SingleSensor]) -> PmLog {
        let raw = |i: usize| s.get(i).filter(|x| x.supported != 0).map(|x| x.value);
        let temp = |i: usize| raw(i).and_then(|v| temp_c(v as f64));
        PmLog {
            edge_c: temp(PMLOG_TEMPERATURE_EDGE).or_else(|| temp(PMLOG_TEMPERATURE_GFX)),
            hotspot_c: temp(PMLOG_TEMPERATURE_HOTSPOT).or_else(|| temp(PMLOG_TEMPERATURE_HOTSPOT_GCD)),
            memory_c: temp(PMLOG_TEMPERATURE_MEM),
            fan_rpm: raw(PMLOG_FAN_RPM).and_then(|v| fan_rpm(v as i64)),
            fan_pct: raw(PMLOG_FAN_PERCENTAGE).and_then(|v| fan_pct(v as f64)),
            // Newer cards report board power; ASIC power is only part of it there.
            power_w: raw(PMLOG_BOARD_POWER)
                .and_then(|v| power_w(v as f64))
                .or_else(|| raw(PMLOG_ASIC_POWER).and_then(|v| power_w(v as f64))),
        }
    }

    /// ADL frees nothing it gets from this callback, and none of the calls used here hand
    /// memory back, so nothing leaks. The process heap never panics; failure returns null.
    extern "C" fn adl_alloc(size: i32) -> *mut c_void {
        use windows::Win32::System::Memory::{GetProcessHeap, HeapAlloc, HEAP_FLAGS};
        if size <= 0 {
            return std::ptr::null_mut();
        }
        // SAFETY: GetProcessHeap has no preconditions.
        match unsafe { GetProcessHeap() } {
            // SAFETY: a valid heap handle and a positive size; HeapAlloc returns null on failure.
            Ok(h) => unsafe { HeapAlloc(h, HEAP_FLAGS(0), size as usize) },
            Err(_) => std::ptr::null_mut(),
        }
    }

    type Ctx = *mut c_void;

    pub(super) struct Adl {
        ctx: Ctx,
        /// ADL does not promise that one context is safe to use from two threads at once.
        lock: Mutex<()>,
        // Dropped after the context is destroyed.
        m: Module,
    }

    // SAFETY: the context is only used under `lock`; the module handle is process-wide.
    unsafe impl Send for Adl {}
    unsafe impl Sync for Adl {}

    impl Drop for Adl {
        fn drop(&mut self) {
            if let Some(f) = self.m.get::<unsafe extern "C" fn(Ctx) -> i32>(b"ADL2_Main_Control_Destroy\0") {
                // SAFETY: the context came from ADL2_Main_Control_Create and is destroyed once.
                unsafe { f(self.ctx) };
            }
        }
    }

    impl Adl {
        fn open() -> Option<Self> {
            let m = Module::load(windows::core::w!("atiadlxx.dll"))?;
            type Create = unsafe extern "C" fn(extern "C" fn(i32) -> *mut c_void, i32, *mut Ctx) -> i32;
            let create: Create = m.get(b"ADL2_Main_Control_Create\0")?;
            let mut ctx: Ctx = std::ptr::null_mut();
            // SAFETY: documented signature; 1 = only adapters with a connected display or active.
            if unsafe { create(adl_alloc, 1, &mut ctx) } != ADL_OK || ctx.is_null() {
                return None;
            }
            Some(Self { ctx, lock: Mutex::new(()), m })
        }

        fn adapters(&self) -> Vec<AdapterRow> {
            let Some(count) = self.m.get::<unsafe extern "C" fn(Ctx, *mut i32) -> i32>(b"ADL2_Adapter_NumberOfAdapters_Get\0")
            else {
                return Vec::new();
            };
            let mut n = 0i32;
            // SAFETY: documented signature, valid out pointer.
            if unsafe { count(self.ctx, &mut n) } != ADL_OK || n <= 0 {
                return Vec::new();
            }
            let n = n.min(64) as usize;
            let Some(info) =
                self.m.get::<unsafe extern "C" fn(Ctx, *mut AdapterInfo, i32) -> i32>(b"ADL2_Adapter_AdapterInfo_Get\0")
            else {
                return Vec::new();
            };
            let size = std::mem::size_of::<AdapterInfo>();
            let mut buf: Vec<AdapterInfo> = (0..n)
                .map(|_| {
                    // SAFETY: AdapterInfo is plain integers and byte arrays; all zero is valid.
                    let mut a: AdapterInfo = unsafe { std::mem::zeroed() };
                    a.i_size = size as i32;
                    a
                })
                .collect();
            // SAFETY: the buffer holds `n` entries and its byte size is passed along.
            if unsafe { info(self.ctx, buf.as_mut_ptr(), (n * size) as i32) } != ADL_OK {
                return Vec::new();
            }
            let active = self.m.get::<unsafe extern "C" fn(Ctx, i32, *mut i32) -> i32>(b"ADL2_Adapter_Active_Get\0");
            buf.iter()
                .map(|a| AdapterRow {
                    index: a.i_adapter_index,
                    bus: a.i_bus_number,
                    device: a.i_device_number,
                    vendor: a.i_vendor_id,
                    present: a.i_present != 0,
                    active: active.is_some_and(|f| {
                        let mut s = 0i32;
                        // SAFETY: documented signature, valid out pointer.
                        (unsafe { f(self.ctx, a.i_adapter_index, &mut s) }) == ADL_OK && s != 0
                    }),
                    has_udid: a.str_udid[0] != 0,
                    name: c_str(&a.str_adapter_name),
                })
                .collect()
        }

        /// Overdrive version of the card, if the driver says.
        fn overdrive_version(&self, index: i32) -> Option<i32> {
            let f: unsafe extern "C" fn(Ctx, i32, *mut i32, *mut i32, *mut i32) -> i32 =
                self.m.get(b"ADL2_Overdrive_Caps\0")?;
            let (mut supported, mut enabled, mut version) = (0i32, 0i32, 0i32);
            // SAFETY: documented signature, valid out pointers.
            (unsafe { f(self.ctx, index, &mut supported, &mut enabled, &mut version) } == ADL_OK).then_some(version)
        }

        fn pmlog(&self, index: i32) -> Option<PmLog> {
            let f: unsafe extern "C" fn(Ctx, i32, *mut PmLogDataOutput) -> i32 =
                self.m.get(b"ADL2_New_QueryPMLogData_Get\0")?;
            let mut out = Box::new(PmLogDataOutput {
                size: std::mem::size_of::<PmLogDataOutput>() as i32,
                sensors: [SingleSensor::default(); ADL_PMLOG_MAX_SENSORS],
            });
            // SAFETY: documented signature; the struct has the header's layout.
            (unsafe { f(self.ctx, index, &mut *out) } == ADL_OK).then(|| decode_pmlog(&out.sensors))
        }

        /// Older cards (Overdrive 5 to 7): temperatures only.
        fn legacy(&self, index: i32, version: i32) -> PmLog {
            let mut r = PmLog::default();
            if version == 7 {
                if let Some(f) = self.m.get::<unsafe extern "C" fn(Ctx, i32, i32, *mut i32) -> i32>(b"ADL2_OverdriveN_Temperature_Get\0") {
                    let get = |t: i32| {
                        let mut v = 0i32;
                        // SAFETY: documented signature, valid out pointer.
                        (unsafe { f(self.ctx, index, t, &mut v) } == ADL_OK).then_some(v)
                    };
                    // Edge comes in millidegrees, the others in whole degrees.
                    r.edge_c = get(ODN_TEMP_EDGE).and_then(|v| temp_c(v as f64 / 1000.0));
                    r.memory_c = get(ODN_TEMP_MEM).and_then(|v| temp_c(v as f64));
                    r.hotspot_c = get(ODN_TEMP_HOTSPOT).and_then(|v| temp_c(v as f64));
                }
            }
            if r.edge_c.is_none() {
                if let Some(f) = self.m.get::<unsafe extern "C" fn(Ctx, i32, i32, *mut AdlTemperature) -> i32>(b"ADL2_Overdrive5_Temperature_Get\0") {
                    let mut t = AdlTemperature { i_size: std::mem::size_of::<AdlTemperature>() as i32, i_temperature: 0 };
                    // SAFETY: documented signature; thermal controller 0.
                    if unsafe { f(self.ctx, index, 0, &mut t) } == ADL_OK {
                        r.edge_c = temp_c(t.i_temperature as f64 / 1000.0);
                    }
                }
            }
            r
        }

        fn sensors(&self, a: &AdapterRow) -> GpuSensors {
            let name = if a.name.is_empty() { "AMD Radeon".to_string() } else { a.name.clone() };
            let mut g = GpuSensors::empty(name, GpuVendor::Amd, "AMD ADL");
            let p = match self.overdrive_version(a.index) {
                Some(v) if v < 8 => self.legacy(a.index, v),
                _ => self.pmlog(a.index).unwrap_or_default(),
            };
            g.edge_c = p.edge_c;
            g.hotspot_c = p.hotspot_c;
            g.memory_c = p.memory_c;
            g.fan_rpm = p.fan_rpm;
            g.fan_pct = p.fan_pct;
            g.power_w = p.power_w;
            g
        }
    }

    static LIB: Slot<Adl> = Slot::new();

    pub(super) fn read() -> Vec<GpuSensors> {
        let Some(a) = LIB.get_or_try(Adl::open) else { return Vec::new() };
        let _g = a.lock.lock().unwrap_or_else(|e| e.into_inner());
        pick_adapters(&a.adapters()).iter().map(|r| a.sensors(r)).collect()
    }
}

// ---------- Intel: Graphics Control Library ----------

mod intel {
    use super::*;

    const CTL_RESULT_SUCCESS: i32 = 0;
    const CTL_INIT_FLAG_USE_LEVEL_ZERO: u32 = 1;
    /// CTL_MAKE_VERSION(1, 1), the header's CTL_IMPL_VERSION.
    const CTL_IMPL_VERSION: u32 = (1 << 16) | 1;
    const CTL_DEVICE_TYPE_GRAPHICS: u32 = 1;
    const INTEL_VENDOR_ID: u32 = 0x8086;
    const CTL_MAX_DEVICE_NAME_LEN: usize = 100;
    const CTL_MAX_RESERVED_SIZE: usize = 108;
    // ctl_temp_sensors_t.
    pub(super) const CTL_TEMP_SENSORS_GLOBAL: u32 = 0;
    pub(super) const CTL_TEMP_SENSORS_GPU: u32 = 1;
    pub(super) const CTL_TEMP_SENSORS_MEMORY: u32 = 2;
    // ctl_fan_speed_units_t.
    const CTL_FAN_SPEED_UNITS_RPM: u32 = 0;
    const CTL_FAN_SPEED_UNITS_PERCENT: u32 = 1;

    type Handle = *mut c_void;

    /// ctl_init_args_t.
    #[repr(C)]
    pub(super) struct InitArgs {
        pub size: u32,
        pub version: u8,
        pub app_version: u32,
        pub flags: u32,
        pub supported_version: u32,
        pub application_uid: [u8; 16],
    }

    /// ctl_device_adapter_properties_t, version 2.
    #[repr(C)]
    pub(super) struct AdapterProperties {
        pub size: u32,
        pub version: u8,
        pub p_device_id: *mut c_void,
        pub device_id_size: u32,
        pub device_type: u32,
        pub supported_subfunction_flags: u32,
        pub driver_version: u64,
        pub firmware_version: [u64; 3],
        pub pci_vendor_id: u32,
        pub pci_device_id: u32,
        pub rev_id: u32,
        pub num_eus_per_sub_slice: u32,
        pub num_sub_slices_per_slice: u32,
        pub num_slices: u32,
        pub name: [u8; CTL_MAX_DEVICE_NAME_LEN],
        pub graphics_adapter_properties: u32,
        pub frequency: u32,
        pub pci_subsys_id: u16,
        pub pci_subsys_vendor_id: u16,
        pub adapter_bdf: [u8; 3],
        pub num_xe_cores: u32,
        pub reserved: [u8; CTL_MAX_RESERVED_SIZE],
    }

    /// ctl_temp_properties_t.
    #[repr(C)]
    pub(super) struct TempProperties {
        pub size: u32,
        pub version: u8,
        pub kind: u32,
        pub max_temperature: f64,
    }

    /// Temperatures by sensor type: GPU is the core, a global sensor stands in only when there is no GPU sensor.
    pub(super) fn sort_temps(readings: &[(u32, f64)]) -> (Option<f32>, Option<f32>) {
        let first = |kind: u32| readings.iter().filter(|r| r.0 == kind).find_map(|r| temp_c(r.1));
        let core = first(CTL_TEMP_SENSORS_GPU).or_else(|| first(CTL_TEMP_SENSORS_GLOBAL));
        (core, first(CTL_TEMP_SENSORS_MEMORY))
    }

    pub(super) struct Igcl {
        api: Handle,
        lock: Mutex<()>,
        // Dropped after ctlClose.
        m: Module,
    }

    // SAFETY: the API handle is only used under `lock`; the module handle is process-wide.
    unsafe impl Send for Igcl {}
    unsafe impl Sync for Igcl {}

    impl Drop for Igcl {
        fn drop(&mut self) {
            if let Some(f) = self.m.get::<unsafe extern "C" fn(Handle) -> i32>(b"ctlClose\0") {
                // SAFETY: the handle came from ctlInit and is closed once.
                unsafe { f(self.api) };
            }
        }
    }

    impl Igcl {
        fn open() -> Option<Self> {
            let m = Module::load(windows::core::w!("ControlLib.dll"))?;
            let init: unsafe extern "C" fn(*mut InitArgs, *mut Handle) -> i32 = m.get(b"ctlInit\0")?;
            let mut args = InitArgs {
                size: std::mem::size_of::<InitArgs>() as u32,
                version: 0,
                app_version: CTL_IMPL_VERSION,
                // Level Zero is needed for telemetry.
                flags: CTL_INIT_FLAG_USE_LEVEL_ZERO,
                supported_version: 0,
                application_uid: [0; 16],
            };
            let mut api: Handle = std::ptr::null_mut();
            // SAFETY: documented signature; Size and Version are set.
            if unsafe { init(&mut args, &mut api) } != CTL_RESULT_SUCCESS || api.is_null() {
                return None;
            }
            Some(Self { api, lock: Mutex::new(()), m })
        }

        /// Two-call enumeration: count first, then the handles.
        fn handles(&self, name: &'static [u8], owner: Handle) -> Vec<Handle> {
            let Some(f) = self.m.get::<unsafe extern "C" fn(Handle, *mut u32, *mut Handle) -> i32>(name) else {
                return Vec::new();
            };
            let mut n = 0u32;
            // SAFETY: documented signature; a null array asks for the count.
            if unsafe { f(owner, &mut n, std::ptr::null_mut()) } != CTL_RESULT_SUCCESS || n == 0 {
                return Vec::new();
            }
            let mut n = n.min(16);
            let mut v = vec![std::ptr::null_mut(); n as usize];
            // SAFETY: the array holds `n` handles.
            if unsafe { f(owner, &mut n, v.as_mut_ptr()) } != CTL_RESULT_SUCCESS {
                return Vec::new();
            }
            v.truncate(n as usize);
            v.retain(|h| !h.is_null());
            v
        }

        /// Name of an Intel graphics device; `None` for anything else.
        fn device_name(&self, d: Handle) -> Option<String> {
            let f: unsafe extern "C" fn(Handle, *mut AdapterProperties) -> i32 = self.m.get(b"ctlGetDeviceProperties\0")?;
            let mut luid = [0u8; 8];
            // SAFETY: all fields are integers, byte arrays or a raw pointer; all zero is valid.
            let mut p: AdapterProperties = unsafe { std::mem::zeroed() };
            p.size = std::mem::size_of::<AdapterProperties>() as u32;
            p.version = 2;
            p.p_device_id = luid.as_mut_ptr().cast();
            p.device_id_size = luid.len() as u32;
            // SAFETY: documented signature; pDeviceID points at an 8-byte LUID buffer.
            if unsafe { f(d, &mut p) } != CTL_RESULT_SUCCESS {
                return None;
            }
            (p.device_type == CTL_DEVICE_TYPE_GRAPHICS && p.pci_vendor_id == INTEL_VENDOR_ID).then(|| {
                let n = c_str(&p.name);
                if n.is_empty() { "Intel Graphics".to_string() } else { n }
            })
        }

        fn temps(&self, d: Handle) -> Vec<(u32, f64)> {
            let (Some(props), Some(state)) = (
                self.m.get::<unsafe extern "C" fn(Handle, *mut TempProperties) -> i32>(b"ctlTemperatureGetProperties\0"),
                self.m.get::<unsafe extern "C" fn(Handle, *mut f64) -> i32>(b"ctlTemperatureGetState\0"),
            ) else {
                return Vec::new();
            };
            self.handles(b"ctlEnumTemperatureSensors\0", d)
                .into_iter()
                .filter_map(|t| {
                    let mut p = TempProperties {
                        size: std::mem::size_of::<TempProperties>() as u32,
                        version: 0,
                        kind: u32::MAX,
                        max_temperature: 0.0,
                    };
                    let mut c = 0f64;
                    // SAFETY: documented signatures, valid out pointers.
                    let ok = unsafe { props(t, &mut p) } == CTL_RESULT_SUCCESS && unsafe { state(t, &mut c) } == CTL_RESULT_SUCCESS;
                    ok.then_some((p.kind, c))
                })
                .collect()
        }

        /// RPM and percent of the first fan that reports a speed.
        fn fan(&self, d: Handle) -> (Option<u32>, Option<f32>) {
            let Some(f) = self.m.get::<unsafe extern "C" fn(Handle, u32, *mut i32) -> i32>(b"ctlFanGetState\0") else {
                return (None, None);
            };
            let get = |h: Handle, units: u32| {
                let mut v = -1i32;
                // SAFETY: documented signature; -1 means the speed cannot be measured.
                (unsafe { f(h, units, &mut v) } == CTL_RESULT_SUCCESS).then_some(v)
            };
            self.handles(b"ctlEnumFans\0", d)
                .into_iter()
                .map(|h| {
                    (
                        get(h, CTL_FAN_SPEED_UNITS_RPM).and_then(|v| fan_rpm(v as i64)),
                        get(h, CTL_FAN_SPEED_UNITS_PERCENT).and_then(|v| fan_pct(v as f64)),
                    )
                })
                .find(|(r, p)| r.is_some() || p.is_some())
                .unwrap_or((None, None))
        }
    }

    static LIB: Slot<Igcl> = Slot::new();

    pub(super) fn read() -> Vec<GpuSensors> {
        let Some(l) = LIB.get_or_try(Igcl::open) else { return Vec::new() };
        let _g = l.lock.lock().unwrap_or_else(|e| e.into_inner());
        l.handles(b"ctlEnumerateDevices\0", l.api)
            .into_iter()
            .filter_map(|d| {
                let mut g = GpuSensors::empty(l.device_name(d)?, GpuVendor::Intel, "Intel IGCL");
                (g.edge_c, g.memory_c) = sort_temps(&l.temps(d));
                (g.fan_rpm, g.fan_pct) = l.fan(d);
                Some(g)
            })
            .collect()
    }
}

// ---------- NVIDIA: NVML ----------

mod nvidia {
    use super::*;

    const NVML_SUCCESS: i32 = 0;
    const NVML_FI_DEV_MEMORY_TEMP: u32 = 82;

    type Dev = *mut c_void;

    /// nvmlFieldValue_t. `value` is the 8-byte nvmlValue_t union.
    #[repr(C)]
    #[derive(Clone, Copy, Default, Debug)]
    pub(super) struct FieldValue {
        pub field_id: u32,
        pub scope_id: u32,
        pub timestamp: i64,
        pub latency_usec: i64,
        pub value_type: u32,
        pub nvml_return: i32,
        pub value: u64,
    }

    /// nvmlFanSpeedInfo_t, version 1.
    #[repr(C)]
    pub(super) struct FanSpeedInfo {
        pub version: u32,
        pub fan: u32,
        pub speed: u32,
    }

    /// Number held in a field value, by its nvmlValueType_t. `None` when the driver returned an error.
    pub(super) fn field_number(f: &FieldValue) -> Option<f64> {
        if f.nvml_return != NVML_SUCCESS {
            return None;
        }
        let v = f.value;
        Some(match f.value_type {
            0 => f64::from_bits(v),
            // Unsigned int, and unsigned long (32 bits on Windows).
            1 | 2 => v as u32 as f64,
            3 => v as f64,
            4 => v as i64 as f64,
            5 => v as u32 as i32 as f64,
            6 => v as u16 as f64,
            _ => return None,
        })
    }

    pub(super) struct Nvml {
        m: Module,
    }

    impl Drop for Nvml {
        fn drop(&mut self) {
            // NVML counts init calls; this balances ours.
            if let Some(f) = self.m.get::<unsafe extern "C" fn() -> i32>(b"nvmlShutdown\0") {
                // SAFETY: nvmlInit_v2 succeeded for this instance.
                unsafe { f() };
            }
        }
    }

    impl Nvml {
        fn open() -> Option<Self> {
            let m = Module::load(windows::core::w!("nvml.dll"))?;
            let init: unsafe extern "C" fn() -> i32 = m.get(b"nvmlInit_v2\0")?;
            // SAFETY: documented signature; NVML may be initialised more than once.
            (unsafe { init() } == NVML_SUCCESS).then_some(Self { m })
        }

        fn u32_of(&self, name: &'static [u8], d: Dev) -> Option<u32> {
            let f: unsafe extern "C" fn(Dev, *mut u32) -> i32 = self.m.get(name)?;
            let mut v = 0u32;
            // SAFETY: documented signature, valid out pointer.
            (unsafe { f(d, &mut v) } == NVML_SUCCESS).then_some(v)
        }

        fn devices(&self) -> Vec<Dev> {
            let (Some(count), Some(by_index)) = (
                self.m.get::<unsafe extern "C" fn(*mut u32) -> i32>(b"nvmlDeviceGetCount_v2\0"),
                self.m.get::<unsafe extern "C" fn(u32, *mut Dev) -> i32>(b"nvmlDeviceGetHandleByIndex_v2\0"),
            ) else {
                return Vec::new();
            };
            let mut n = 0u32;
            // SAFETY: documented signature, valid out pointer.
            if unsafe { count(&mut n) } != NVML_SUCCESS {
                return Vec::new();
            }
            (0..n.min(16))
                .filter_map(|i| {
                    let mut d: Dev = std::ptr::null_mut();
                    // SAFETY: documented signature, valid out pointer.
                    (unsafe { by_index(i, &mut d) } == NVML_SUCCESS && !d.is_null()).then_some(d)
                })
                .collect()
        }

        fn name(&self, d: Dev) -> Option<String> {
            let f: unsafe extern "C" fn(Dev, *mut u8, u32) -> i32 = self.m.get(b"nvmlDeviceGetName\0")?;
            let mut buf = [0u8; 96];
            // SAFETY: the buffer length is passed along.
            (unsafe { f(d, buf.as_mut_ptr(), buf.len() as u32) } == NVML_SUCCESS).then(|| c_str(&buf))
        }

        fn core_temp(&self, d: Dev) -> Option<f32> {
            let f: unsafe extern "C" fn(Dev, i32, *mut u32) -> i32 = self.m.get(b"nvmlDeviceGetTemperature\0")?;
            let mut v = 0u32;
            // SAFETY: documented signature; sensor 0 = GPU.
            (unsafe { f(d, 0, &mut v) } == NVML_SUCCESS).then_some(v).and_then(|v| temp_c(v as f64))
        }

        /// Only some cards (mostly HBM data-centre parts) report this.
        fn memory_temp(&self, d: Dev) -> Option<f32> {
            let f: unsafe extern "C" fn(Dev, i32, *mut FieldValue) -> i32 = self.m.get(b"nvmlDeviceGetFieldValues\0")?;
            let mut v = FieldValue { field_id: NVML_FI_DEV_MEMORY_TEMP, ..Default::default() };
            // SAFETY: documented signature; one entry with its field id set.
            if unsafe { f(d, 1, &mut v) } != NVML_SUCCESS {
                return None;
            }
            field_number(&v).and_then(temp_c)
        }

        fn fan(&self, d: Dev) -> (Option<u32>, Option<f32>) {
            if self.u32_of(b"nvmlDeviceGetNumFans\0", d).unwrap_or(0) == 0 {
                return (None, None);
            }
            let pct = self.m.get::<unsafe extern "C" fn(Dev, u32, *mut u32) -> i32>(b"nvmlDeviceGetFanSpeed_v2\0").and_then(|f| {
                let mut v = 0u32;
                // SAFETY: documented signature; fan 0.
                (unsafe { f(d, 0, &mut v) } == NVML_SUCCESS).then_some(v)
            });
            // Only newer drivers have this export.
            let rpm = self.m.get::<unsafe extern "C" fn(Dev, *mut FanSpeedInfo) -> i32>(b"nvmlDeviceGetFanSpeedRPM\0").and_then(|f| {
                let size = std::mem::size_of::<FanSpeedInfo>() as u32;
                let mut i = FanSpeedInfo { version: size | (1 << 24), fan: 0, speed: 0 };
                // SAFETY: documented signature; versioned struct.
                (unsafe { f(d, &mut i) } == NVML_SUCCESS).then_some(i.speed)
            });
            (rpm.and_then(|v| fan_rpm(v as i64)), pct.and_then(|v| fan_pct(v as f64)))
        }
    }

    // SAFETY: NVML is thread safe; the module handle is process-wide.
    unsafe impl Send for Nvml {}
    unsafe impl Sync for Nvml {}

    static LIB: Slot<Nvml> = Slot::new();

    pub(super) fn read() -> Vec<GpuSensors> {
        let Some(l) = LIB.get_or_try(Nvml::open) else { return Vec::new() };
        l.devices()
            .into_iter()
            .map(|d| {
                let name = l.name(d).filter(|n| !n.is_empty()).unwrap_or_else(|| "NVIDIA".into());
                let mut g = GpuSensors::empty(name, GpuVendor::Nvidia, "NVIDIA NVML");
                g.edge_c = l.core_temp(d);
                g.memory_c = l.memory_temp(d);
                (g.fan_rpm, g.fan_pct) = l.fan(d);
                g.power_w = l.u32_of(b"nvmlDeviceGetPowerUsage\0", d).and_then(|mw| power_w(mw as f64 / 1000.0));
                g
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::amd::*;
    use super::intel::*;
    use super::nvidia::*;
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn adl_struct_layouts_match_headers() {
        // AdapterInfo: 4 ints, 6 strings of ADL_MAX_PATH (256), 7 more ints on Windows.
        assert_eq!(size_of::<AdapterInfo>(), 1572);
        assert_eq!(offset_of!(AdapterInfo, i_bus_number), 264);
        assert_eq!(offset_of!(AdapterInfo, str_adapter_name), 280);
        assert_eq!(offset_of!(AdapterInfo, i_present), 792);
        assert_eq!(offset_of!(AdapterInfo, i_os_display_index), 1568);
        assert_eq!(size_of::<SingleSensor>(), 8);
        // int size + ADL_PMLOG_MAX_SENSORS (256) sensors.
        assert_eq!(size_of::<PmLogDataOutput>(), 2052);
        assert_eq!(size_of::<AdlTemperature>(), 8);
    }

    #[test]
    fn igcl_struct_layouts_match_headers() {
        assert_eq!(size_of::<InitArgs>(), 36);
        assert_eq!(offset_of!(InitArgs, app_version), 8);
        assert_eq!(offset_of!(InitArgs, application_uid), 20);
        assert_eq!(size_of::<AdapterProperties>(), 320);
        assert_eq!(offset_of!(AdapterProperties, p_device_id), 8);
        assert_eq!(offset_of!(AdapterProperties, driver_version), 32);
        assert_eq!(offset_of!(AdapterProperties, pci_vendor_id), 64);
        assert_eq!(offset_of!(AdapterProperties, name), 88);
        assert_eq!(offset_of!(AdapterProperties, adapter_bdf), 200);
        assert_eq!(offset_of!(AdapterProperties, num_xe_cores), 204);
        assert_eq!(size_of::<TempProperties>(), 24);
        assert_eq!(offset_of!(TempProperties, max_temperature), 16);
    }

    #[test]
    fn nvml_struct_layouts_match_headers() {
        assert_eq!(size_of::<FieldValue>(), 40);
        assert_eq!(offset_of!(FieldValue, value_type), 24);
        assert_eq!(offset_of!(FieldValue, value), 32);
        assert_eq!(size_of::<FanSpeedInfo>(), 12);
    }

    #[test]
    fn plausibility_limits() {
        assert_eq!(temp_c(0.0), None);
        assert_eq!(temp_c(1.0), Some(1.0));
        assert_eq!(temp_c(125.0), Some(125.0));
        assert_eq!(temp_c(125.5), None);
        assert_eq!(temp_c(54000.0), None);
        assert_eq!(temp_c(f64::NAN), None);
        assert_eq!(fan_rpm(0), None);
        assert_eq!(fan_rpm(-1), None);
        assert_eq!(fan_rpm(1450), Some(1450));
        assert_eq!(fan_rpm(10_001), None);
        assert_eq!(fan_pct(0.0), None);
        assert_eq!(fan_pct(37.0), Some(37.0));
        assert_eq!(fan_pct(101.0), None);
        assert_eq!(power_w(0.0), None);
        assert_eq!(power_w(-3.0), None);
        assert_eq!(power_w(212.5), Some(212.5));
        assert_eq!(c_str(b"Radeon RX 7900 XTX\0junk"), "Radeon RX 7900 XTX");
    }

    fn pmlog_fixture(entries: &[(usize, i32)]) -> Vec<SingleSensor> {
        let mut s = vec![SingleSensor::default(); 256];
        for &(i, v) in entries {
            s[i] = SingleSensor { supported: 1, value: v };
        }
        s
    }

    #[test]
    fn pmlog_decodes_rdna3_like_card() {
        let s = pmlog_fixture(&[
            (PMLOG_TEMPERATURE_EDGE, 54),
            (PMLOG_TEMPERATURE_HOTSPOT, 71),
            (PMLOG_TEMPERATURE_MEM, 62),
            (PMLOG_FAN_RPM, 1320),
            (PMLOG_FAN_PERCENTAGE, 34),
            (PMLOG_ASIC_POWER, 150),
            (PMLOG_BOARD_POWER, 287),
        ]);
        let p = decode_pmlog(&s);
        assert_eq!(p.edge_c, Some(54.0));
        assert_eq!(p.hotspot_c, Some(71.0));
        assert_eq!(p.memory_c, Some(62.0));
        assert_eq!(p.fan_rpm, Some(1320));
        assert_eq!(p.fan_pct, Some(34.0));
        assert_eq!(p.power_w, Some(287.0));
    }

    #[test]
    fn pmlog_skips_unsupported_zero_and_garbage() {
        let mut s = pmlog_fixture(&[
            (PMLOG_TEMPERATURE_GFX, 48),
            (PMLOG_TEMPERATURE_HOTSPOT_GCD, 66),
            (PMLOG_TEMPERATURE_MEM, 54000),
            (PMLOG_FAN_RPM, 0),
            (PMLOG_ASIC_POWER, 95),
        ]);
        // A value the driver marks unsupported is ignored even if non-zero.
        s[PMLOG_TEMPERATURE_EDGE] = SingleSensor { supported: 0, value: 40 };
        s[PMLOG_FAN_PERCENTAGE] = SingleSensor { supported: 0, value: 30 };
        let p = decode_pmlog(&s);
        assert_eq!(p.edge_c, Some(48.0));
        assert_eq!(p.hotspot_c, Some(66.0));
        assert_eq!(p.memory_c, None);
        assert_eq!(p.fan_rpm, None);
        assert_eq!(p.fan_pct, None);
        assert_eq!(p.power_w, Some(95.0));
        assert_eq!(decode_pmlog(&[]), PmLog::default());
    }

    fn row(index: i32, bus: i32, vendor: i32, present: bool, active: bool) -> AdapterRow {
        AdapterRow {
            index,
            bus,
            device: 0,
            vendor,
            present,
            active,
            has_udid: true,
            name: format!("card {bus}"),
        }
    }

    #[test]
    fn adapters_deduped_by_bus_and_filtered() {
        let rows = vec![
            row(0, 3, 0x1002, true, false),
            row(1, 3, 0x1002, true, true),
            row(2, 3, 0x1002, false, false),
            row(3, 8, 0x1002, false, false),
            row(4, 9, 0x10DE, true, true),
            row(5, 12, 0x1002, true, false),
            AdapterRow { has_udid: false, ..row(6, 14, 0x1002, true, true) },
        ];
        let picked = pick_adapters(&rows);
        let idx: Vec<i32> = picked.iter().map(|r| r.index).collect();
        // Bus 3 keeps its active index, bus 8 is neither present nor active, bus 9 is not AMD.
        assert_eq!(idx, vec![1, 5]);
    }

    #[test]
    fn igcl_temps_by_sensor_type() {
        let r = [(CTL_TEMP_SENSORS_GLOBAL, 70.0), (CTL_TEMP_SENSORS_GPU, 61.5), (CTL_TEMP_SENSORS_MEMORY, 58.0), (5, 30.0)];
        assert_eq!(sort_temps(&r), (Some(61.5), Some(58.0)));
        // No GPU sensor: the global one stands in; a bogus memory reading is dropped.
        let r = [(CTL_TEMP_SENSORS_GLOBAL, 66.0), (CTL_TEMP_SENSORS_MEMORY, 0.0)];
        assert_eq!(sort_temps(&r), (Some(66.0), None));
        assert_eq!(sort_temps(&[]), (None, None));
    }

    #[test]
    fn nvml_field_values_decode_by_type() {
        let f = |value_type: u32, value: u64| FieldValue { value_type, value, ..Default::default() };
        assert_eq!(field_number(&f(1, 64)), Some(64.0));
        assert_eq!(field_number(&f(0, 71.5f64.to_bits())), Some(71.5));
        assert_eq!(field_number(&f(5, (-5i32) as u32 as u64)), Some(-5.0));
        assert_eq!(field_number(&f(3, 90)), Some(90.0));
        assert_eq!(field_number(&f(9, 1)), None);
        // NVML_ERROR_NOT_SUPPORTED (3): the value is undefined.
        assert_eq!(field_number(&FieldValue { nvml_return: 3, ..f(1, 64) }), None);
        assert_eq!(field_number(&f(1, 0)).and_then(temp_c), None);
    }

    #[test]
    fn failed_load_is_retried_later_not_cached() {
        let slot: Slot<u32> = Slot::new();
        assert_eq!(slot.get_or_try(|| None), None);
        // Within the retry pause nothing is tried.
        assert_eq!(slot.get_or_try(|| Some(1)), None);
        *slot.last_try.lock().unwrap() = Some(Instant::now() - RETRY - Duration::from_secs(1));
        assert_eq!(slot.get_or_try(|| Some(7)), Some(&7));
        // Once loaded it stays.
        assert_eq!(slot.get_or_try(|| Some(9)), Some(&7));
    }

    #[test]
    fn readings_are_plausible_or_absent() {
        for g in super::read() {
            assert!(!g.name.is_empty());
            for t in [g.edge_c, g.hotspot_c, g.memory_c].into_iter().flatten() {
                assert!((1.0..=125.0).contains(&t), "{g:?}");
            }
            assert!(g.fan_rpm.is_none_or(|r| (1..=10_000).contains(&r)), "{g:?}");
            assert!(g.power_w.is_none_or(|w| w > 0.0), "{g:?}");
        }
    }

    /// Prints what this PC's drivers report.
    #[test]
    #[ignore]
    fn probe() {
        for g in super::read() {
            println!("{g:?}");
        }
    }
}
