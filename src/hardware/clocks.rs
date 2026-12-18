//! Live CPU and GPU clocks for the Sensors page and the Automatic fan mode.
//!
//! CPU: Windows' own counters, the way Task Manager computes "Speed": the base frequency
//! (`Processor Frequency`) times `% Processor Performance`. `% Performance Limit` says how far the
//! firmware or Windows hold the processor below its normal maximum (heat, power, battery).
//!
//! GPU: the NVIDIA driver (NVML) when present, which also reports why it slows the clock; otherwise
//! the clock the driver reports to the Windows graphics kernel (every vendor with WDDM 2.4 node
//! data). A value nobody reports stays `None`; nothing is estimated.

use serde::{Deserialize, Serialize};

use crate::hardware::pdh::PdhCounter;

/// Effective processor clock.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CpuClock {
    /// Effective clock (MHz), averaged over all cores.
    pub mhz: f32,
    /// Base clock (MHz) as Windows reports it.
    pub base_mhz: f32,
    /// `% Processor Performance`: 100 = base clock, above 100 = boost.
    pub perf_pct: f32,
    /// `% Performance Limit`: below 100 = held back by heat, power or a power plan (`None` = not
    /// reported).
    pub limit_pct: Option<f32>,
}

/// Where a graphics clock came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GpuClockSource {
    #[default]
    NvidiaDriver,
    WindowsGraphicsKernel,
}

impl GpuClockSource {
    pub const fn label(self) -> &'static str {
        match self {
            GpuClockSource::NvidiaDriver => "NVML",
            GpuClockSource::WindowsGraphicsKernel => "D3DKMT",
        }
    }
}

/// Graphics core clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuClock {
    pub name: String,
    pub mhz: f32,
    /// Highest clock the driver names (`None` = not reported). Boost can go above it.
    pub max_mhz: Option<f32>,
    /// The driver says it slows the clock because of heat or a hardware brake (`None` = this
    /// driver does not say).
    pub throttled: Option<bool>,
    pub source: GpuClockSource,
}

/// One reading of both clocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Clocks {
    pub cpu: Option<CpuClock>,
    pub gpu: Option<GpuClock>,
}

/// The three processor counters, kept open because `% Processor Performance` is a rate.
pub struct CpuCounters {
    perf: PdhCounter,
    base: PdhCounter,
    limit: Option<PdhCounter>,
}

const TOTAL: &str = "\\Processor Information(_Total)";

/// First value a counter reports.
fn single(c: &mut PdhCounter) -> Option<f64> {
    let mut v = None;
    c.for_each(|_, x| {
        if v.is_none() {
            v = Some(x);
        }
    });
    v
}

/// Effective clock from the base clock (MHz) and `% Processor Performance`; `None` for values no
/// processor runs at.
pub fn effective_mhz(base_mhz: f64, perf_pct: f64) -> Option<f32> {
    let mhz = base_mhz * perf_pct / 100.0;
    ((100.0..=10_000.0).contains(&base_mhz) && perf_pct > 0.0 && mhz.is_finite() && mhz <= 12_000.0)
        .then_some(mhz as f32)
}

impl CpuCounters {
    pub fn new() -> Option<Self> {
        Some(Self {
            perf: PdhCounter::new(&format!("{TOTAL}\\% Processor Performance"))?,
            base: PdhCounter::new(&format!("{TOTAL}\\Processor Frequency"))?,
            limit: PdhCounter::new(&format!("{TOTAL}\\% Performance Limit")),
        })
    }

    pub fn sample(&mut self) -> Option<CpuClock> {
        let perf = single(&mut self.perf)?;
        let base = single(&mut self.base)?;
        let mhz = effective_mhz(base, perf)?;
        let limit_pct = self
            .limit
            .as_mut()
            .and_then(single)
            .filter(|l| l.is_finite() && *l > 0.0 && *l <= 100.0)
            .map(|l| l as f32);
        Some(CpuClock { mhz, base_mhz: base as f32, perf_pct: perf as f32, limit_pct })
    }
}

/// Graphics clock: the NVIDIA driver first, then the busiest-clocked adapter the graphics kernel
/// reports.
pub fn read_gpu() -> Option<GpuClock> {
    if let Some(c) = crate::hardware::nvml::graphics_clock() {
        let name = crate::hardware::nvml::gpus().into_iter().next().map_or_else(|| "NVIDIA".into(), |g| g.name);
        return Some(GpuClock {
            name,
            mhz: c.mhz as f32,
            max_mhz: c.max_mhz.map(|m| m as f32),
            throttled: c.throttled,
            source: GpuClockSource::NvidiaDriver,
        });
    }
    crate::hardware::d3dkmt::adapter_clocks()
        .into_iter()
        .max_by(|a, b| a.mhz.total_cmp(&b.mhz))
        .map(|a| GpuClock {
            name: a.name,
            mhz: a.mhz,
            max_mhz: a.max_mhz,
            throttled: None,
            source: GpuClockSource::WindowsGraphicsKernel,
        })
}

/// MHz as "4.62 GHz" (from 1000 MHz) or "850 MHz".
pub fn format_mhz(mhz: f32) -> String {
    if mhz >= 1000.0 {
        format!("{:.2} GHz", mhz / 1000.0)
    } else {
        format!("{mhz:.0} MHz")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_clock_is_base_times_performance() {
        assert_eq!(effective_mhz(3800.0, 121.5), Some(4617.0));
        assert_eq!(effective_mhz(3800.0, 0.0), None);
        assert_eq!(effective_mhz(0.0, 100.0), None);
        assert_eq!(effective_mhz(f64::NAN, 100.0), None);
        assert_eq!(effective_mhz(3800.0, 1_000.0), None);
    }

    #[test]
    fn clock_text_switches_unit_at_one_gigahertz() {
        assert_eq!(format_mhz(4617.0), "4.62 GHz");
        assert_eq!(format_mhz(850.0), "850 MHz");
    }

    #[test]
    fn live_readings_are_plausible_or_absent() {
        if let Some(mut c) = CpuCounters::new() {
            std::thread::sleep(std::time::Duration::from_millis(300));
            if let Some(r) = c.sample() {
                println!("{r:?}");
                assert!(r.mhz > 100.0 && r.mhz < 12_000.0);
                assert!(r.limit_pct.is_none_or(|l| l > 0.0 && l <= 100.0));
            }
        }
        if let Some(g) = read_gpu() {
            println!("{g:?}");
            assert!(g.mhz >= 50.0 && g.mhz <= 10_000.0);
        }
    }
}
