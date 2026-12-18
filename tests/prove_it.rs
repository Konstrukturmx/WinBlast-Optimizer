//! "Prove it" (2.0): before/after measurements with the spread; overlapping ranges are
//! "no measurable change"; start-up time counts only Windows starts after "before".

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{TimeZone, Utc};
use winblast0::app::AppState;
use winblast0::backend::SandboxEnv;
use winblast0::tools::prove::{compare, BootRecord, Change, Plan};

const FAST: Plan = Plan { timer_rounds: 20, snapshots: 3, snapshot_gap: Duration::from_millis(5), boots: 10 };

fn wait_measured(s: &mut AppState) {
    let start = Instant::now();
    while s.prove_running {
        s.drain_worker_events();
        assert!(start.elapsed() < Duration::from_secs(30), "measurement");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn boot(day: u32, ms: u64) -> BootRecord {
    BootRecord { when: Utc.with_ymd_and_hms(2026, 12, day, 8, 0, 0).unwrap(), boot_ms: ms }
}

#[test]
fn before_is_kept_after_compares_and_only_later_starts_count() {
    let sbx = SandboxEnv::new();
    sbx.inner.write().unwrap().boot_records = vec![boot(1, 30_000), boot(2, 32_000), boot(3, 31_000)];
    let mut s = AppState::new_with_backend(Arc::new(sbx.clone()));
    s.prove_plan = FAST;
    s.prove_measure(true);
    assert!(!s.prove_running, "no 'after' without a 'before'");

    s.prove_measure(false);
    wait_measured(&mut s);
    let before = s.prove_before.clone().expect("before measured");
    let boot_before = before.boot_s.expect("three recorded starts");
    assert_eq!((boot_before.n, boot_before.median), (3, 31.0));
    assert!(before.timer_us.is_some() && before.memory_mb.is_some() && before.processes.is_some());

    // Kept across a restart of the program (start-up time needs Windows restarts).
    let mut s = AppState::new_with_backend(Arc::new(sbx.clone()));
    s.prove_plan = FAST;
    assert_eq!(s.prove_before.as_ref().map(|b| b.taken_at), Some(before.taken_at));

    // No Windows start since "before": start-up time has no "after" yet.
    s.prove_measure(true);
    wait_measured(&mut s);
    let after = s.prove_after.clone().unwrap();
    assert!(after.boot_s.is_none());
    // The sandbox reports the same memory every time: the ranges overlap.
    assert_eq!(compare(&before.memory_mb.unwrap(), &after.memory_mb.unwrap()), Change::NoMeasurableChange);

    // Two faster starts after "before" count, the older ones do not.
    let later = |secs| BootRecord { when: before.taken_at + chrono::Duration::hours(secs), boot_ms: 20_000 + secs as u64 };
    sbx.inner.write().unwrap().boot_records.extend([later(1), later(2)]);
    s.prove_measure(true);
    wait_measured(&mut s);
    let boot_after = s.prove_after.as_ref().unwrap().boot_s.unwrap();
    assert_eq!(boot_after.n, 2);
    assert_eq!(compare(&boot_before, &boot_after), Change::Lower);

    // A new "before" clears the old "after".
    s.prove_measure(false);
    wait_measured(&mut s);
    assert!(s.prove_after.is_none());
}
