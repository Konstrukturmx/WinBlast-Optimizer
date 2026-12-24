//! Small in-process performance counter reader (no child processes).
//!
//! Counter paths are the English ones (`PdhAddEnglishCounterW`), so they work on every Windows
//! language.

use windows::core::PCWSTR;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER,
    PDH_HQUERY, PDH_MORE_DATA,
};

/// One wildcard counter, e.g. `\GPU Engine(*)\Utilization Percentage`.
pub struct PdhCounter {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    items: Vec<PDH_FMT_COUNTERVALUE_ITEM_W>,
}

// SAFETY: the handles are owned by this value and only used through `&mut self`.
unsafe impl Send for PdhCounter {}

impl Drop for PdhCounter {
    fn drop(&mut self) {
        unsafe {
            let _ = PdhCloseQuery(self.query);
        }
    }
}

impl PdhCounter {
    /// `None` when the counter does not exist on this PC.
    pub fn new(path: &str) -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 || query.is_invalid() {
            return None;
        }
        let mut c = Self { query, counter: PDH_HCOUNTER::default(), items: Vec::new() };
        let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        let added = unsafe { PdhAddEnglishCounterW(c.query, PCWSTR(wide.as_ptr()), 0, &mut c.counter) };
        if added != 0 || c.counter.is_invalid() {
            return None;
        }
        // Rates need an earlier sample to compare with.
        unsafe { PdhCollectQueryData(c.query) };
        Some(c)
    }

    /// Call `each` with every instance name and value; `false` when nothing could be read.
    pub fn for_each(&mut self, mut each: impl FnMut(&str, f64)) -> bool {
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return false;
        }
        let item_size = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        // Instances can appear between the calls, so a too small buffer is retried.
        for _ in 0..4 {
            let mut size = (self.items.len() * item_size) as u32;
            let mut count = 0u32;
            let buffer = (!self.items.is_empty()).then_some(self.items.as_mut_ptr());
            let rc =
                unsafe { PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, buffer) };
            if rc == PDH_MORE_DATA {
                let want = (size as usize).div_ceil(item_size) + 16;
                self.items.resize(want.max(self.items.len() * 2), PDH_FMT_COUNTERVALUE_ITEM_W::default());
                continue;
            }
            if rc != 0 || buffer.is_none() {
                return false;
            }
            for item in self.items.iter().take(count as usize) {
                let status = item.FmtValue.CStatus;
                if item.szName.is_null() || (status != PDH_CSTATUS_VALID_DATA && status != PDH_CSTATUS_NEW_DATA) {
                    continue;
                }
                let value = unsafe { item.FmtValue.Anonymous.doubleValue };
                if let (true, Ok(name)) = (value.is_finite(), unsafe { item.szName.to_string() }) {
                    each(&name, value);
                }
            }
            return true;
        }
        false
    }
}

/// Busiest graphics engine of any adapter (%), from the per-process engine instances
/// (`pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D`). Does not touch the driver, so it does not wake
/// a sleeping laptop GPU.
pub struct GpuLoad {
    counter: PdhCounter,
    per_engine: std::collections::HashMap<String, f64>,
}

/// Engine part of an instance name, without the process.
pub fn engine_of(instance: &str) -> Option<&str> {
    let i = instance.find("_luid_")?;
    Some(&instance[i + 1..])
}

impl GpuLoad {
    pub fn new() -> Option<Self> {
        Some(Self {
            counter: PdhCounter::new("\\GPU Engine(*)\\Utilization Percentage")?,
            per_engine: Default::default(),
        })
    }

    pub fn sample(&mut self) -> Option<f32> {
        self.per_engine.clear();
        let per_engine = &mut self.per_engine;
        let read = self.counter.for_each(|name, v| {
            if let Some(engine) = engine_of(name) {
                match per_engine.get_mut(engine) {
                    Some(sum) => *sum += v,
                    None => {
                        per_engine.insert(engine.to_string(), v);
                    }
                }
            }
        });
        if !read || self.per_engine.is_empty() {
            return None;
        }
        let max = self.per_engine.values().fold(0.0f64, |a, &b| a.max(b));
        Some(max.clamp(0.0, 100.0) as f32)
    }
}

/// Hottest ACPI thermal zone in °C, if a zone reports anything.
pub struct ThermalZones {
    counter: PdhCounter,
    throttle: Option<PdhCounter>,
}

/// Tenths of Kelvin to °C; `None` outside 0 to 107 °C.
pub fn decikelvin_to_c(v: f64) -> Option<f32> {
    (v > 2732.0 && v < 4232.0).then_some(((v - 2732.0) / 10.0) as f32)
}

impl ThermalZones {
    pub fn new() -> Option<Self> {
        Some(Self {
            counter: PdhCounter::new("\\Thermal Zone Information(*)\\High Precision Temperature")?,
            throttle: PdhCounter::new("\\Thermal Zone Information(*)\\Throttle Reasons"),
        })
    }

    /// Hottest zone and whether Windows reports a throttle reason (`None` = not reported).
    pub fn sample(&mut self) -> Option<(f32, Option<bool>)> {
        let mut hottest: Option<f32> = None;
        self.counter.for_each(|_, v| {
            if let Some(c) = decikelvin_to_c(v) {
                hottest = Some(hottest.map_or(c, |h| h.max(c)));
            }
        });
        let throttling = self.throttle.as_mut().and_then(|t| {
            let mut any = None;
            t.for_each(|_, v| any = Some(any.unwrap_or(false) || v as u64 != 0));
            any
        });
        hottest.map(|c| (c, throttling))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_name_drops_the_process() {
        let a = engine_of("pid_4_luid_0x00000000_0x0000E3A1_phys_0_eng_0_engtype_3D");
        let b = engine_of("pid_912_luid_0x00000000_0x0000E3A1_phys_0_eng_0_engtype_3D");
        assert_eq!(a, b);
        assert!(a.unwrap().ends_with("engtype_3D"));
        assert_eq!(engine_of("nonsense"), None);
    }

    #[test]
    fn zone_temperature_conversion_rejects_nonsense() {
        assert!((decikelvin_to_c(3082.0).unwrap() - 35.0).abs() < 0.01);
        assert_eq!(decikelvin_to_c(0.0), None);
        assert_eq!(decikelvin_to_c(9999.0), None);
        assert_eq!(decikelvin_to_c(f64::NAN), None);
    }

    #[test]
    fn missing_counter_is_none_and_reading_never_panics() {
        assert!(PdhCounter::new("\\No Such Object(*)\\No Such Counter").is_none());
        if let Some(mut g) = GpuLoad::new() {
            for _ in 0..2 {
                if let Some(v) = g.sample() {
                    assert!((0.0..=100.0).contains(&v));
                }
            }
        }
        if let Some(mut z) = ThermalZones::new() {
            let _ = z.sample();
        }
    }
}
