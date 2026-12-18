//! "Prove it" (2.0): measure before and after a change, with the spread, and say plainly when
//! there is no measurable difference.
//!
//! Every number is measured here; nothing is estimated:
//! - **Timer latency:** how much later than asked a 1 ms sleep wakes up (the Windows timer and
//!   scheduler), many times in a row.
//! - **Memory in use** and **running programs:** several readings a second apart.
//! - **Start-up time:** Windows' own boot records (event 100 of the Diagnostics-Performance log).
//!   Starts after the "before" measurement count as "after", so it needs restarts in between.
//!
//! A change counts only when the two ranges do not overlap; otherwise the result is
//! "No measurable change", which is a valid outcome.

use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::backend::SystemBackend;

/// Median and range of a set of readings.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spread {
    pub median: f64,
    pub low: f64,
    pub high: f64,
    pub n: usize,
}

/// Median and range of the finite values; `None` when there are none.
pub fn spread(values: &[f64]) -> Option<Spread> {
    let mut v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    let median = if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 };
    Some(Spread { median, low: v[0], high: v[n - 1], n })
}

/// What happened between two measurements of one quantity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Every "after" reading is below every "before" reading.
    Lower,
    /// Every "after" reading is above every "before" reading.
    Higher,
    /// The ranges overlap.
    NoMeasurableChange,
}

pub fn compare(before: &Spread, after: &Spread) -> Change {
    if after.high < before.low {
        Change::Lower
    } else if after.low > before.high {
        Change::Higher
    } else {
        Change::NoMeasurableChange
    }
}

/// One Windows start, from the Diagnostics-Performance log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootRecord {
    pub when: DateTime<Utc>,
    pub boot_ms: u64,
}

/// Read Windows' boot records from `wevtutil` XML output (event 100: `BootTime` in ms).
pub fn parse_boot_records(xml: &str) -> Vec<BootRecord> {
    let mut out = Vec::new();
    for event in xml.split("<Event ").skip(1) {
        let when = attr_after(event, "SystemTime=").and_then(|t| DateTime::parse_from_rfc3339(&t).ok());
        let ms = data_value(event, "BootTime").and_then(|v| v.parse::<u64>().ok());
        if let (Some(when), Some(boot_ms)) = (when, ms) {
            if boot_ms > 0 {
                out.push(BootRecord { when: when.with_timezone(&Utc), boot_ms });
            }
        }
    }
    out.sort_by_key(|b| b.when);
    out
}

fn attr_after(s: &str, name: &str) -> Option<String> {
    let rest = &s[s.find(name)? + name.len()..];
    let quote = rest.chars().next().filter(|c| *c == '\'' || *c == '"')?;
    let rest = &rest[1..];
    Some(rest[..rest.find(quote)?].to_string())
}

fn data_value(s: &str, name: &str) -> Option<String> {
    for q in ['\'', '"'] {
        let tag = format!("<Data Name={q}{name}{q}>");
        if let Some(i) = s.find(&tag) {
            let rest = &s[i + tag.len()..];
            return Some(rest[..rest.find('<')?].trim().to_string());
        }
    }
    None
}

/// How late a 1 ms sleep wakes up, in microseconds, `rounds` times.
pub fn sleep_overshoot_us(rounds: usize) -> Vec<f64> {
    (0..rounds)
        .map(|_| {
            let t = Instant::now();
            std::thread::sleep(Duration::from_millis(1));
            (t.elapsed().as_secs_f64() * 1e6 - 1000.0).max(0.0)
        })
        .collect()
}

/// One measurement ("before" or "after").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProveSet {
    pub taken_at: DateTime<Utc>,
    pub timer_us: Option<Spread>,
    pub memory_mb: Option<Spread>,
    pub processes: Option<Spread>,
    pub boot_s: Option<Spread>,
}

/// How many readings each measurement takes.
#[derive(Debug, Clone, Copy)]
pub struct Plan {
    pub timer_rounds: usize,
    pub snapshots: usize,
    pub snapshot_gap: Duration,
    /// At most this many boot records count (the newest).
    pub boots: usize,
}

impl Plan {
    pub const NORMAL: Plan = Plan { timer_rounds: 300, snapshots: 5, snapshot_gap: Duration::from_secs(1), boots: 10 };
}

/// Measure now. `boots_after`: count only starts after this time (the "after" measurement);
/// `None` counts the newest starts up to now (the "before" measurement).
pub fn measure(backend: &dyn SystemBackend, plan: Plan, boots_after: Option<DateTime<Utc>>) -> ProveSet {
    let taken_at = Utc::now();
    let timer_us = spread(&sleep_overshoot_us(plan.timer_rounds));
    let mut memory = Vec::new();
    let mut procs = Vec::new();
    for i in 0..plan.snapshots {
        if i > 0 {
            std::thread::sleep(plan.snapshot_gap);
        }
        let snap = backend.capture_latency();
        if snap.total_ram_mb > 0 {
            memory.push(snap.used_ram_mb as f64);
        }
        // 0 = could not be read.
        if snap.process_count > 0 {
            procs.push(snap.process_count as f64);
        }
    }
    let boots: Vec<f64> = backend
        .boot_records()
        .iter()
        .rev()
        .filter(|b| boots_after.is_none_or(|t| b.when > t))
        .take(plan.boots)
        .map(|b| b.boot_ms as f64 / 1000.0)
        .collect();
    ProveSet { taken_at, timer_us, memory_mb: spread(&memory), processes: spread(&procs), boot_s: spread(&boots) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spread_is_median_and_range_of_finite_values() {
        let s = spread(&[3.0, 1.0, f64::NAN, 2.0, 10.0]).unwrap();
        assert_eq!((s.median, s.low, s.high, s.n), (2.5, 1.0, 10.0, 4));
        assert_eq!(spread(&[f64::INFINITY]), None);
        assert_eq!(spread(&[5.0]).unwrap().median, 5.0);
    }

    #[test]
    fn only_ranges_that_do_not_overlap_count_as_a_change() {
        let a = spread(&[10.0, 11.0, 12.0]).unwrap();
        assert_eq!(compare(&a, &spread(&[7.0, 8.0, 9.0]).unwrap()), Change::Lower);
        assert_eq!(compare(&a, &spread(&[13.0, 14.0]).unwrap()), Change::Higher);
        // Medians differ, ranges overlap: no measurable change.
        assert_eq!(compare(&a, &spread(&[9.0, 9.5, 10.5]).unwrap()), Change::NoMeasurableChange);
    }

    #[test]
    fn boot_records_are_read_from_wevtutil_xml() {
        let xml = "<Events><Event xmlns='x'><System><EventID>100</EventID><TimeCreated SystemTime='2026-12-01T08:00:00.1234567Z'/></System>\
            <EventData><Data Name='BootTsVersion'>2</Data><Data Name='BootTime'>31250</Data></EventData></Event>\
            <Event xmlns='x'><System><TimeCreated SystemTime=\"2026-11-30T08:00:00Z\"/></System><EventData><Data Name=\"BootTime\">28000</Data></EventData></Event>\
            <Event xmlns='x'><System><TimeCreated SystemTime='garbage'/></System><EventData><Data Name='BootTime'>1</Data></EventData></Event></Events>";
        let b = parse_boot_records(xml);
        assert_eq!(b.len(), 2, "the unreadable record is left out");
        assert_eq!(b[0].boot_ms, 28000, "oldest first");
        assert_eq!(b[1].boot_ms, 31250);
    }
}
