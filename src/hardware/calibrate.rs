//! Calibrate: measure how hot this PC's processor runs at a few boost-clock caps and set the
//! Cool, Balanced and Performance caps from the result, instead of a formula made on one chip.
//!
//! Runs only on the user's click and only with a real CPU sensor. The processor is loaded on
//! every logical CPU except the first two (the window stays responsive), each cap for a short
//! step; the original cap is written back at the end, whatever happens.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::core::backend::SystemBackend;
use crate::hardware::parking;
use crate::hardware::profile::HwProfile;
use crate::hardware::thermal_modes::{FreqCalibration, PERFBOOSTMODE, PROCFREQMAX, PROCFREQMAX1, PROCTHROTTLEMAX};

/// Seconds per step: settle, then average.
const SETTLE_S: u64 = 12;
const MEASURE_S: u64 = 8;

/// Caps to measure, as multiples of the base clock (low-base mobile parts boost much further).
pub fn steps_for(base_mhz: u32) -> Vec<u32> {
    let mults: &[f32] = if base_mhz >= 2800 {
        &[1.0, 1.06, 1.12, 1.18, 1.24, 1.30]
    } else if base_mhz >= 2000 {
        &[1.0, 1.2, 1.4, 1.6, 1.8, 2.0]
    } else {
        &[1.0, 1.4, 1.8, 2.2, 2.6, 3.0]
    };
    mults.iter().map(|m| ((base_mhz as f32 * m / 100.0).round() * 100.0) as u32).collect()
}

/// Temperature each mode may reach under full load, from the processor's limit.
pub fn targets(tjmax: f32) -> (f32, f32, f32) {
    // On the Ryzen 5 7600 (limit 95 °C) the 1.9.0 caps ran at 55 °C (Cool) and 68 °C
    // (Performance); Balanced sits between.
    (tjmax - 38.0, tjmax - 32.0, tjmax - 20.0)
}

/// Pick the caps from (cap MHz, average °C) results: for each mode the highest cap that stayed
/// at or below its target, the lowest cap when none did, and always rising Cool ≤ Balanced ≤
/// Performance. `None` without usable results.
pub fn choose(results: &[(u32, f32)], tjmax: f32) -> Option<(u32, u32, u32)> {
    let mut r: Vec<(u32, f32)> = results.iter().copied().filter(|(c, t)| *c > 0 && t.is_finite()).collect();
    r.sort_by_key(|x| x.0);
    let lowest = r.first()?.0;
    let pick = |target: f32| r.iter().filter(|(_, t)| *t <= target).map(|x| x.0).max().unwrap_or(lowest);
    let (tc, tb, tp) = targets(tjmax);
    let cool = pick(tc);
    let balanced = pick(tb).max(cool);
    let performance = pick(tp).max(balanced);
    Some((cool, balanced, performance))
}

/// Full load on logical CPUs 2.. (or 1.. on small machines); stops when `stop` is set.
fn start_load(stop: Arc<AtomicBool>) -> Vec<std::thread::JoinHandle<()>> {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(64);
    let first = if n > 4 { 2 } else { 1.min(n - 1) };
    (first..n)
        .map(|cpu| {
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                // SAFETY: pins this worker thread to one logical CPU.
                unsafe { SetThreadAffinityMask(GetCurrentThread(), 1usize << cpu) };
                let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ cpu as u64;
                let mut f = [1.0f64; 8];
                while !stop.load(Ordering::Relaxed) {
                    for _ in 0..100_000 {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        for v in f.iter_mut() {
                            *v = v.mul_add(1.000_000_1, (x & 7) as f64 * 1e-9);
                        }
                    }
                    std::hint::black_box((x, f));
                }
            })
        })
        .collect()
}

/// A real processor sensor reading (the ACPI zone does not count).
fn cpu_temp() -> Option<(f32, f32)> {
    crate::hardware::cpu_temp::read().map(|r| (r.celsius, r.tjmax.unwrap_or(95.0)))
}

/// Run the calibration. `progress(step, total)` after each step; `cancel` stops early (the
/// original cap is restored either way).
pub fn run(
    backend: &dyn SystemBackend,
    p: &HwProfile,
    mut progress: impl FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<FreqCalibration, String> {
    let base = p.base_mhz.ok_or("the base clock is unknown")?;
    let (_, tjmax) = cpu_temp().ok_or("no CPU temperature sensor")?;
    let scheme = backend.get_active_power_scheme().map_err(|e| e.to_string())?;
    let read = |s: &str| backend.read_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, s).ok();
    let caps: Vec<(&str, (u32, u32))> = [PROCFREQMAX, PROCFREQMAX1].into_iter().filter_map(|s| read(s).map(|v| (s, v))).collect();
    if caps.is_empty() {
        return Err("the clock cap setting is not available".into());
    }
    // Boost on and full processor state while measuring (Silent turns boost off); put back after.
    let boost: Vec<(&str, (u32, u32))> = [PERFBOOSTMODE, PROCTHROTTLEMAX].into_iter().filter_map(|s| read(s).map(|v| (s, v))).collect();
    let originals: Vec<(&str, (u32, u32))> = caps.iter().chain(boost.iter()).copied().collect();
    for (s, v) in [(PERFBOOSTMODE, 2u32), (PROCTHROTTLEMAX, 100)] {
        if boost.iter().any(|b| b.0 == s) {
            backend
                .write_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, s, Some(v), Some(v), true)
                .map_err(|e| e.to_string())?;
        }
    }
    let write = |mhz: u32| {
        for (s, _) in &caps {
            backend
                .write_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, s, Some(mhz), Some(mhz), true)
                .map_err(|e| e.to_string())?;
        }
        Ok::<(), String>(())
    };

    let steps = steps_for(base);
    let stop = Arc::new(AtomicBool::new(false));
    let load = start_load(Arc::clone(&stop));
    let mut results = Vec::new();
    let mut outcome = Ok(());
    for (i, &cap) in steps.iter().enumerate() {
        if let Err(e) = write(cap) {
            outcome = Err(e);
            break;
        }
        let started = Instant::now();
        let mut temps = Vec::new();
        while started.elapsed() < Duration::from_secs(SETTLE_S + MEASURE_S) {
            if cancel.load(Ordering::Relaxed) {
                outcome = Err("cancelled".into());
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
            if started.elapsed() >= Duration::from_secs(SETTLE_S) {
                if let Some((t, _)) = cpu_temp() {
                    temps.push(t);
                }
            }
        }
        if outcome.is_err() {
            break;
        }
        if temps.is_empty() {
            outcome = Err("the CPU sensor stopped answering".into());
            break;
        }
        let avg = temps.iter().sum::<f32>() / temps.len() as f32;
        results.push((cap, avg));
        progress(i + 1, steps.len());
        // Already at the limit: higher caps only get hotter.
        if avg >= tjmax - 5.0 {
            break;
        }
    }
    stop.store(true, Ordering::Relaxed);
    for h in load {
        let _ = h.join();
    }
    // The original caps go back whatever happened above.
    for (s, (ac, dc)) in &originals {
        let _ = backend.write_power_setting_index(Some(&scheme), parking::SUB_PROCESSOR, s, Some(*ac), Some(*dc), true);
    }
    outcome?;
    tracing::info!("calibration results (MHz, °C): {results:?}");
    let (cool, balanced, performance) = choose(&results, tjmax).ok_or("no usable measurement")?;
    Ok(FreqCalibration { cpu: p.brand.clone(), base_mhz: base, cool, balanced, performance })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_rise_from_base() {
        for base in [1400, 2400, 3800] {
            let s = steps_for(base);
            assert_eq!(s[0], ((base as f32 / 100.0).round() * 100.0) as u32);
            assert!(s.windows(2).all(|w| w[0] < w[1]), "{s:?}");
        }
        assert_eq!(steps_for(3800), vec![3800, 4000, 4300, 4500, 4700, 4900]);
    }

    #[test]
    fn choose_matches_the_ryzen_7600_measurements() {
        // Sweep from the 1.9.0 host tests: 4.2 GHz 53 °C, 4.5 GHz 59 °C, 4.8 GHz 88 °C.
        let r = [(3800, 47.0), (4000, 50.0), (4300, 55.0), (4500, 59.0), (4700, 72.0), (4900, 90.0)];
        assert_eq!(choose(&r, 95.0), Some((4300, 4500, 4700)));
    }

    #[test]
    fn choose_always_rises_and_falls_back_to_the_lowest() {
        // A hot PC: nothing stays under any target.
        let hot = [(3800, 85.0), (4000, 90.0)];
        assert_eq!(choose(&hot, 95.0), Some((3800, 3800, 3800)));
        // A very cool PC: everything fits.
        let cold = [(2400, 40.0), (2900, 42.0), (3400, 45.0)];
        assert_eq!(choose(&cold, 100.0), Some((3400, 3400, 3400)));
        assert_eq!(choose(&[], 95.0), None);
        assert_eq!(choose(&[(4000, f32::NAN)], 95.0), None);
    }
}
