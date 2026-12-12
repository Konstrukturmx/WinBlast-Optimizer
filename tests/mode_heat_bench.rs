//! Thermal-mode heat benchmark on real hardware (1.9.0). CHANGES POWER SETTINGS: it applies every
//! thermal mode in turn, loads the CPU, records the CPU's own temperature and the work done, then
//! restores the original settings.
//!
//! Run elevated (PawnIO needs it), with WinBlast0 closed:
//! `WINBLAST_HEAT_BENCH=1 WINBLAST_HEAT_OUT=<dir> cargo test --release --test mode_heat_bench -- --ignored --nocapture`
//! Optional: WINBLAST_HEAT_LOAD_S (default 90), WINBLAST_HEAT_MODES (e.g. "0,4").
//!
//! The load threads never run on logical CPUs 0 and 1.

use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::backend::RealBackend;
use winblast0::hardware::cpu_temp;
use winblast0::hardware::thermal_modes::{apply_levers, ThermalMode};

/// Stop loading if the CPU sits at its limit this long (Zen 4 holds 95 °C by design; no need to).
const LIMIT_C: f32 = 95.0;
const LIMIT_S: u32 = 10;

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn temp() -> Option<f32> {
    cpu_temp::read().map(|r| r.celsius)
}

/// Busy threads on CPUs 2..n; returns the stop flag, the work counter and the handles.
fn start_load() -> (Arc<AtomicBool>, Arc<AtomicU64>, Vec<std::thread::JoinHandle<()>>) {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    let stop = Arc::new(AtomicBool::new(false));
    let work = Arc::new(AtomicU64::new(0));
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(64);
    let handles = (2..n.max(3))
        .map(|cpu| {
            let (stop, work) = (Arc::clone(&stop), Arc::clone(&work));
            std::thread::spawn(move || {
                unsafe { SetThreadAffinityMask(GetCurrentThread(), 1usize << cpu) };
                let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ cpu as u64;
                let mut f = [1.0f64; 8];
                while !stop.load(Ordering::Relaxed) {
                    for _ in 0..200_000 {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        for v in f.iter_mut() {
                            *v = v.mul_add(1.000_000_1, (x & 7) as f64 * 1e-9);
                        }
                    }
                    std::hint::black_box((x, f));
                    work.fetch_add(1, Ordering::Relaxed);
                }
            })
        })
        .collect();
    (stop, work, handles)
}

/// Cool down (below 52 °C or 90 s), then load for `secs`; returns (avg °C of the last half,
/// max °C, work/s of the last half). Writes the series to `csv`.
fn load_run(label: &str, secs: u64, csv: &mut std::fs::File) -> (f32, f32, f64) {
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(90) {
        if temp().is_some_and(|t| t < 52.0) && t0.elapsed() > Duration::from_secs(15) {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    let (stop, work, handles) = start_load();
    let (mut temps, mut works, mut last, mut at_limit) = (Vec::new(), Vec::new(), 0u64, 0u32);
    for s in 1..=secs {
        std::thread::sleep(Duration::from_secs(1));
        let w = work.load(Ordering::Relaxed);
        let dw = w - last;
        last = w;
        let t = temp().unwrap_or(f32::NAN);
        writeln!(csv, "{label},load,{s},{t:.2},{dw}").unwrap();
        temps.push(t);
        works.push(dw as f64);
        at_limit = if t >= LIMIT_C { at_limit + 1 } else { 0 };
        if at_limit >= LIMIT_S {
            break;
        }
    }
    stop.store(true, Ordering::Relaxed);
    for h in handles {
        let _ = h.join();
    }
    let half = temps.len() / 2;
    let w_avg = works[half..].iter().sum::<f64>() / (works.len() - half).max(1) as f64;
    (avg(&temps[half..]), temps.iter().copied().fold(f32::NAN, f32::max), w_avg)
}

/// Boost on, 100 % max state, then caps of the maximum processor frequency (MHz, 0 = none).
/// `WINBLAST_HEAT_CAPS` = comma list; `WINBLAST_HEAT_EPP` = energy preference (default 15).
#[test]
#[ignore]
fn freq_cap_sweep() {
    use winblast0::core::backend::SystemBackend;
    use winblast0::hardware::parking::SUB_PROCESSOR;
    use winblast0::hardware::thermal_modes::{PERFBOOSTMODE, PERFEPP, PROCTHROTTLEMAX};
    const PROCFREQMAX: &str = "75b0ae3f-bce0-45a7-8c89-c9611c25e100";
    if std::env::var("WINBLAST_HEAT_BENCH").as_deref() != Ok("1") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("WINBLAST_HEAT_OUT").unwrap_or_else(|_| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    assert!(temp().is_some(), "no CPU temperature");
    let caps: Vec<u32> = std::env::var("WINBLAST_HEAT_CAPS")
        .unwrap_or_else(|_| "3800,4200,4500,4800,5000,0".into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let epp = env_u64("WINBLAST_HEAT_EPP", 15) as u32;
    let secs = env_u64("WINBLAST_HEAT_LOAD_S", 60);
    let b = RealBackend;
    let scheme = b.get_active_power_scheme().unwrap();
    let settings = [PERFBOOSTMODE, PROCTHROTTLEMAX, PERFEPP, PROCFREQMAX];
    let originals: Vec<_> = settings.iter().map(|s| b.read_power_setting_index(Some(&scheme), SUB_PROCESSOR, s).ok()).collect();
    let mut csv = std::fs::File::create(out.join("freq_sweep.csv")).unwrap();
    writeln!(csv, "cap,phase,t_s,temp_c,work").unwrap();
    let mut rows = Vec::new();
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for (s, v) in [(PERFBOOSTMODE, 2), (PROCTHROTTLEMAX, 100), (PERFEPP, epp)] {
            b.write_power_setting_index(Some(&scheme), SUB_PROCESSOR, s, Some(v), Some(v), false).unwrap();
        }
        for &cap in &caps {
            b.write_power_setting_index(Some(&scheme), SUB_PROCESSOR, PROCFREQMAX, Some(cap), Some(cap), true).unwrap();
            let (a, m, w) = load_run(&cap.to_string(), secs, &mut csv);
            println!("cap {cap:>5} MHz: avg {a:.1} °C, max {m:.1} °C, work/s {w:.0}");
            rows.push((cap, a, m, w));
        }
    }));
    for (s, o) in settings.iter().zip(&originals) {
        if let Some((ac, dc)) = o {
            let _ = b.write_power_setting_index(Some(&scheme), SUB_PROCESSOR, s, Some(*ac), Some(*dc), false);
        }
    }
    let mut f = std::fs::File::create(out.join("freq_sweep_summary.txt")).unwrap();
    writeln!(f, "EPP {epp}\ncap_MHz  avg_C  max_C  work/s").unwrap();
    for (c, a, m, w) in &rows {
        writeln!(f, "{c:>7} {a:>6.1} {m:>6.1} {w:>7.0}").unwrap();
    }
    assert!(run.is_ok());
}

#[derive(Default, Debug)]
struct ModeResult {
    mode: String,
    idle_c: f32,
    load_avg_c: f32,
    load_max_c: f32,
    secs_to_80: Option<u64>,
    work_per_s: f64,
    stopped_at_limit: bool,
}

fn avg(v: &[f32]) -> f32 {
    if v.is_empty() {
        f32::NAN
    } else {
        v.iter().sum::<f32>() / v.len() as f32
    }
}

#[test]
#[ignore]
fn mode_heat_bench() {
    if std::env::var("WINBLAST_HEAT_BENCH").as_deref() != Ok("1") {
        eprintln!("set WINBLAST_HEAT_BENCH=1 to run (changes power settings)");
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("WINBLAST_HEAT_OUT").unwrap_or_else(|_| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    assert!(temp().is_some(), "no CPU temperature (elevated? PawnIO installed?)");
    let load_s = env_u64("WINBLAST_HEAT_LOAD_S", 90);
    let modes: Vec<ThermalMode> = match std::env::var("WINBLAST_HEAT_MODES") {
        Ok(v) => v.split(',').filter_map(|s| ThermalMode::from_index(s.trim().parse().ok()?)).collect(),
        // The cooling ladder, then Default (Windows' own settings) for comparison.
        Err(_) => ThermalMode::ALL.iter().copied().chain([ThermalMode::Default]).collect(),
    };

    let backend = RealBackend;
    // Own ledger: the originals recorded here are what the last step restores.
    let ledger = StateLedger::new(&out.join("heat_bench_ledger.db")).unwrap();
    let mut csv = std::fs::File::create(out.join("heat_bench.csv")).unwrap();
    writeln!(csv, "mode,phase,t_s,temp_c,work").unwrap();
    let mut results = Vec::new();

    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for &mode in &modes {
            let name = format!("{mode:?}");
            let steps = apply_levers(&backend, &ledger, mode, false);
            println!("== {name}: {}", steps.iter().map(|s| format!("{}={:?}", s.what, s.status)).collect::<Vec<_>>().join(", "));

            // Cool down to a common start, then measure idle.
            let t0 = Instant::now();
            while t0.elapsed() < Duration::from_secs(120) {
                if temp().is_some_and(|t| t < 50.0) && t0.elapsed() > Duration::from_secs(20) {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
            let mut idle = Vec::new();
            for s in 0..15 {
                if let Some(t) = temp() {
                    idle.push(t);
                    writeln!(csv, "{name},idle,{s},{t:.2},").unwrap();
                }
                std::thread::sleep(Duration::from_secs(1));
            }

            let (stop, work, handles) = start_load();
            let mut series = Vec::new();
            let mut at_limit = 0u32;
            let mut to80 = None;
            let started = Instant::now();
            let mut last_work = 0u64;
            let mut work_tail = Vec::new();
            for s in 1..=load_s {
                std::thread::sleep(Duration::from_secs(1));
                let w = work.load(Ordering::Relaxed);
                let dw = w - last_work;
                last_work = w;
                if let Some(t) = temp() {
                    series.push(t);
                    writeln!(csv, "{name},load,{s},{t:.2},{dw}").unwrap();
                    if t >= 80.0 && to80.is_none() {
                        to80 = Some(s);
                    }
                    at_limit = if t >= LIMIT_C { at_limit + 1 } else { 0 };
                }
                if s > load_s / 3 {
                    work_tail.push(dw as f64);
                }
                if at_limit >= LIMIT_S {
                    break;
                }
            }
            stop.store(true, Ordering::Relaxed);
            for h in handles {
                let _ = h.join();
            }
            let secs = started.elapsed().as_secs_f64();
            let tail_from = series.len().saturating_sub(series.len() * 2 / 3);
            let r = ModeResult {
                mode: name.clone(),
                idle_c: avg(&idle),
                load_avg_c: avg(&series[tail_from..]),
                load_max_c: series.iter().copied().fold(f32::NAN, f32::max),
                secs_to_80: to80,
                work_per_s: if work_tail.is_empty() { last_work as f64 / secs } else { work_tail.iter().sum::<f64>() / work_tail.len() as f64 },
                stopped_at_limit: at_limit >= LIMIT_S,
            };
            println!("   {r:?}");
            results.push(r);
            csv.flush().unwrap();
        }
    }));

    // Always put the user's settings back.
    let restored = apply_levers(&backend, &ledger, ThermalMode::Default, true);
    println!("== restore: {}", restored.iter().map(|s| format!("{}={:?}", s.what, s.status)).collect::<Vec<_>>().join(", "));

    let mut summary = std::fs::File::create(out.join("heat_bench_summary.txt")).unwrap();
    writeln!(summary, "mode        idle°C  load_avg°C  load_max°C  s_to_80  work/s   limit").unwrap();
    for r in &results {
        writeln!(
            summary,
            "{:<11} {:>6.1} {:>11.1} {:>11.1} {:>8} {:>8.0} {:>6}",
            r.mode,
            r.idle_c,
            r.load_avg_c,
            r.load_max_c,
            r.secs_to_80.map_or("-".into(), |s| s.to_string()),
            r.work_per_s,
            r.stopped_at_limit
        )
        .unwrap();
    }
    println!("{}", std::fs::read_to_string(out.join("heat_bench_summary.txt")).unwrap());
    assert!(run.is_ok(), "benchmark panicked (settings were restored)");
}

/// Calibrate on this PC (1.9.1): measures the caps, prints them, restores the original settings.
#[test]
#[ignore]
fn calibrate_this_pc() {
    if std::env::var("WINBLAST_HEAT_BENCH").as_deref() != Ok("1") {
        eprintln!("set WINBLAST_HEAT_BENCH=1 to run (loads the CPU for about 2 minutes)");
        return;
    }
    let p = winblast0::hardware::profile::HwProfile::get();
    println!("== profile: {} ({:?})", p.summary(), p);
    let cancel = AtomicBool::new(false);
    let res = winblast0::hardware::calibrate::run(&RealBackend, p, |i, n| println!("== calibrate step {i}/{n}"), &cancel);
    println!("== calibrate: {res:?}");
    assert!(res.is_ok(), "{res:?}");
}
