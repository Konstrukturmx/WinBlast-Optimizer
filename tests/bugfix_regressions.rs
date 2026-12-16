//! One test per bug found in the 2026-12 scan of the whole program. Sandbox only.

use std::sync::Arc;
use std::time::{Duration, Instant};

use winblast0::app::{read_active_scheme_prior, record_history_row, AppState, EngineMode, StagedTransition};
use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::backend::{SandboxEnv, SystemBackend};
use winblast0::core::risk::load_embedded_rules;
use winblast0::executor::engine::{
    apply_tweak_with, mutation_guard, plain_original, record_then_change, rollback_entry_with, undo_tweak_with, with_exact_priors,
};
use winblast0::scanner::TweakState;

fn scanned() -> (Arc<SandboxEnv>, AppState) {
    let sbx = SandboxEnv::new();
    sbx.seed_all_tweaks(&load_embedded_rules());
    let sbx = Arc::new(sbx);
    let mut s = AppState::new_with_backend(sbx.clone());
    s.start_scan();
    wait(&mut s, "scan", |s| !s.is_scanning && !s.scan_results.is_empty());
    (sbx, s)
}

fn wait(s: &mut AppState, what: &str, ok: impl Fn(&AppState) -> bool) {
    let start = Instant::now();
    while !ok(s) {
        s.poll_headless();
        assert!(start.elapsed() < Duration::from_secs(20), "{what}: {}", s.status_message);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn off(s: &AppState, n: usize) -> Vec<String> {
    s.scan_results
        .iter()
        .filter(|r| r.current_state == TweakState::NotOptimized)
        .map(|r| r.tweak_id.clone())
        .filter(|id| id != "disable_mouse_acceleration" && !s.instant_skips(id))
        .take(n)
        .collect()
}

#[test]
fn revert_never_applies_the_other_selected_tweaks() {
    for mode in [EngineMode::Normal, EngineMode::Instant] {
        let (_sbx, mut s) = scanned();
        let id = "disable_mouse_acceleration".to_string();
        let l = StateLedger::new(&s.ledger_path).unwrap();
        let t = s.tweaks.iter().find(|t| t.id == id).unwrap().clone();
        apply_tweak_with(&t, &l, s.backend.as_ref()).unwrap();
        s.force_scan();
        wait(&mut s, "rescan", |s| !s.is_scanning);
        let others = off(&s, 3);
        assert_eq!(others.len(), 3);
        if mode == EngineMode::Instant {
            s.toggle_engine_mode();
        }
        s.selected_tweaks.extend(others.iter().cloned());
        s.selected_tweaks.insert(id.clone());
        s.revert_selected();
        if mode == EngineMode::Normal {
            assert_eq!(s.staged_transitions.get(&id), Some(&StagedTransition::StageRevert));
            assert!(others.iter().all(|o| !s.selected_tweaks.contains(o)));
            s.apply_selected();
        }
        wait(&mut s, "revert", |s| !s.is_applying && !s.is_scanning);
        for o in &others {
            assert_ne!(s.get_tweak_scan(o).unwrap().current_state, TweakState::AlreadyOptimized, "{o} {mode:?}");
        }
    }
}

#[test]
fn clearing_the_changelog_keeps_what_undo_needs() {
    let (sbx, mut s) = scanned();
    let l = StateLedger::new(&s.ledger_path).unwrap();
    record_then_change(Some(&l), "privacy_test", "RegistryDword:HKCU\\Software\\WbTest|A", "1", "0", || {
        sbx.reg_set_dword("HKCU", "Software\\WbTest", "A", 0)
    })
    .unwrap();
    record_then_change(Some(&l), "clean", "CleanTargets:x", "", "", || Ok::<(), String>(())).unwrap();
    s.clear_changelog();
    let h = l.get_history().unwrap();
    assert_eq!(h.len(), 1, "{h:?}");
    assert_eq!(h[0].tweak_id, "privacy_test");
}

#[test]
fn one_row_that_cannot_be_restored_does_not_block_the_others() {
    let sbx = SandboxEnv::new();
    let l = StateLedger::in_memory().unwrap();
    for (n, v) in [("A", 1u32), ("B", 2)] {
        sbx.reg_set_dword("HKCU", "Software\\WbTest", n, 0).unwrap();
        l.record_change("t", &format!("RegistryDword:HKCU\\Software\\WbTest|{n}"), &v.to_string(), "0").unwrap();
    }
    l.record_change("t", "RegistryDword:HKCU\\Software\\WbTest|C", "not a number", "0").unwrap();
    assert!(undo_tweak_with("t", &l, &sbx).is_err(), "the failed row is reported");
    assert_eq!(sbx.reg_get_dword("HKCU", "Software\\WbTest", "A"), Some(1));
    assert_eq!(sbx.reg_get_dword("HKCU", "Software\\WbTest", "B"), Some(2));
    let open: Vec<_> = l.get_history().unwrap().into_iter().filter(|e| !e.rolled_back).collect();
    assert_eq!(open.len(), 1, "only the failed row stays");
}

#[test]
fn a_task_or_service_that_is_gone_has_nothing_to_restore() {
    let sbx = SandboxEnv::new();
    let l = StateLedger::in_memory().unwrap();
    l.record_change("t", "ScheduledTask:\\Gone\\Task", "true", "false").unwrap();
    l.record_change("t", "ServiceState:GoneService", "2", "4").unwrap();
    assert_eq!(undo_tweak_with("t", &l, &sbx).unwrap(), Some(2));
}

#[test]
fn undoing_an_older_row_first_is_refused_so_the_original_is_not_lost() {
    let sbx = SandboxEnv::new();
    let l = StateLedger::in_memory().unwrap();
    let (key, name) = ("Software\\WbTest", "V");
    sbx.reg_set_dword("HKCU", key, name, 3).unwrap();
    l.record_change("s", "RegistryDword:HKCU\\Software\\WbTest|V", "1", "2").unwrap();
    l.record_change("s", "RegistryDword:HKCU\\Software\\WbTest|V", "2", "3").unwrap();
    let mut h = l.get_history().unwrap();
    h.sort_by_key(|e| e.id);
    assert!(rollback_entry_with(&h[0], &l, &sbx).is_err());
    rollback_entry_with(&h[1], &l, &sbx).unwrap();
    rollback_entry_with(&h[0], &l, &sbx).unwrap();
    assert_eq!(sbx.reg_get_dword("HKCU", key, name), Some(1));
}

#[test]
fn another_users_hkcu_is_neither_changed_nor_undone() {
    let sbx = SandboxEnv::new();
    let rules = load_embedded_rules();
    sbx.seed_all_tweaks(&rules);
    let l = StateLedger::in_memory().unwrap();
    let t = rules.iter().find(|t| t.id == "disable_mouse_acceleration").unwrap();
    sbx.inner.write().unwrap().session_user = Some(false);
    assert!(apply_tweak_with(t, &l, &sbx).is_err());
    assert!(l.get_history().unwrap().is_empty());
    sbx.inner.write().unwrap().session_user = Some(true);
    apply_tweak_with(t, &l, &sbx).unwrap();
    sbx.inner.write().unwrap().session_user = Some(false);
    assert!(undo_tweak_with(&t.id, &l, &sbx).is_err());
    assert!(l.get_history().unwrap().iter().all(|e| !e.rolled_back));
}

#[test]
fn exact_originals_come_back_also_when_the_value_was_absent_or_unusual() {
    for before in [None, Some(7u32)] {
        let sbx = SandboxEnv::new();
        let l = StateLedger::in_memory().unwrap();
        let (key, name) = ("SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers", "HwSchMode");
        if let Some(v) = before {
            sbx.reg_set_dword("HKLM", key, name, v).unwrap();
        }
        let original = with_exact_priors("false", &[("HKLM", key.into(), name)], None, &sbx);
        assert_eq!(plain_original(&original), "false");
        record_then_change(Some(&l), "gpu_hags", "GpuHags:HwSchMode", &original, "true", || {
            sbx.set_hags(true)?;
            sbx.reg_set_dword("HKLM", key, name, 2).map_err(|e| std::io::Error::other(e.to_string()))
        })
        .unwrap();
        assert_eq!(undo_tweak_with("gpu_hags", &l, &sbx).unwrap(), Some(1));
        assert_eq!(sbx.reg_get_dword("HKLM", key, name), before);
    }
}

#[test]
fn an_absent_service_is_not_counted_as_changed() {
    let sbx = SandboxEnv::new();
    let rules = load_embedded_rules();
    let l = StateLedger::in_memory().unwrap();
    let t = rules.iter().find(|t| t.id == "disable_chrome_update").expect("catalog tweak");
    // Nothing seeded: no Chrome on this PC.
    let n = apply_tweak_with(t, &l, &sbx).unwrap_or(0);
    let rows = l.get_history().unwrap();
    assert!(
        rows.iter().all(|e| !e.action_type.starts_with("ServiceState") && !e.action_type.starts_with("ScheduledTask")),
        "{n}: {rows:?}"
    );
}

#[test]
fn a_program_that_leaves_a_child_behind_does_not_hang_the_caller() {
    // The child keeps the output pipe open for 30 s after cmd itself ended.
    let start = Instant::now();
    let out = winblast0::core::process::SilentCommand::new("cmd")
        .args(["/c", "echo started & start /b ping -n 30 127.0.0.1"])
        .output()
        .unwrap();
    assert!(start.elapsed() < Duration::from_secs(20), "{:?}", start.elapsed());
    assert!(String::from_utf8_lossy(&out.stdout).contains("started"));
}

// ---- 2026-12-16 review: ledger write-ahead and unreadable priors ----

/// A change that fails half-way keeps its row, so what it already changed can be undone.
#[test]
fn failed_partial_change_keeps_its_undo_row() {
    let sbx = SandboxEnv::new();
    let l = StateLedger::in_memory().unwrap();
    sbx.reg_set_dword("HKCU", "Software\\WbTest", "A", 1).unwrap();
    let res = record_then_change(Some(&l), "usb_like", "RegistryDword:HKCU\\Software\\WbTest|A", "1", "0", || {
        sbx.reg_set_dword("HKCU", "Software\\WbTest", "A", 0).map_err(|e| e.to_string())?;
        Err::<(), String>("hub 5 of 8 failed".into())
    });
    assert!(res.is_err());
    assert_eq!(l.pending_count().unwrap(), 0, "the row is confirmed, not left pending");
    let h = l.get_history().unwrap();
    assert_eq!(h.len(), 1, "{h:?}");
    assert_eq!(undo_tweak_with("usb_like", &l, &sbx).unwrap(), Some(1));
    assert_eq!(sbx.reg_get_dword("HKCU", "Software\\WbTest", "A"), Some(1));

    // Irreversible kinds have nothing to restore: a failed one is not shown as done.
    assert!(record_then_change(Some(&l), "clean", "CleanTargets:x", "", "", || Err::<(), String>("no".into())).is_err());
    assert_eq!(l.count_history().unwrap(), 1);
}

/// The mutation lock is re-entrant on one thread: a worker may hold it while it reads the prior
/// and then call `record_then_change`, which takes it again.
#[test]
fn mutation_guard_is_reentrant_for_prior_reads() {
    let l = StateLedger::in_memory().unwrap();
    let _g = mutation_guard();
    let _g2 = mutation_guard();
    record_then_change(Some(&l), "t", "RegistryDword:HKCU\\Software\\WbTest|R", "1", "0", || Ok::<(), String>(())).unwrap();
    assert_eq!(l.count_history().unwrap(), 1);
}

fn rows_for(s: &AppState, tweak_id: &str) -> usize {
    StateLedger::new(&s.ledger_path)
        .unwrap()
        .get_history()
        .unwrap()
        .iter()
        .filter(|e| e.tweak_id == tweak_id)
        .count()
}

/// An unreadable active power plan is an error, not "" recorded as the prior.
#[test]
fn power_plan_switch_refuses_unreadable_prior() {
    let sbx = SandboxEnv::new();
    sbx.inner.write().unwrap().active_power_scheme = String::new();
    assert!(read_active_scheme_prior(&sbx).is_err());
    sbx.inner.write().unwrap().active_power_scheme = "381b4222-f694-41f0-9685-ff5bb260df2e".into();
    assert_eq!(read_active_scheme_prior(&sbx).unwrap(), "381b4222-f694-41f0-9685-ff5bb260df2e");

    sbx.inner.write().unwrap().active_power_scheme = String::new();
    let sbx = Arc::new(sbx);
    let mut s = AppState::new_with_backend(sbx.clone());
    s.set_active_power_plan("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c".into());
    wait(&mut s, "plan", |s| !s.power_scheme_inflight);
    assert_eq!(rows_for(&s, "power_active_scheme"), 0);
    assert_eq!(sbx.inner.read().unwrap().active_power_scheme, "");
    s.activate_winblast_ultimate_power_plan();
    wait(&mut s, "ultimate", |s| !s.power_scheme_inflight);
    assert_eq!(rows_for(&s, "power_ultimate_plan"), 0);
}

/// An unknown GPU or an unreadable USB setting changes nothing and records nothing.
#[test]
fn msi_and_usb_refuse_guessed_priors() {
    let sbx = Arc::new(SandboxEnv::new());
    let mut s = AppState::new_with_backend(sbx.clone());
    s.toggle_gpu_msi("PCI\\VEN_FFFF&DEV_0000\\0".into(), true, 2);
    wait(&mut s, "msi", |s| s.gpu_msi_inflight.is_empty());
    assert_eq!(rows_for(&s, "gpu_msi_mode"), 0);

    s.toggle_usb_power_saving(true);
    wait(&mut s, "usb", |s| !s.usb_power_inflight);
    assert_eq!(rows_for(&s, "power_usb_hub_idle"), 0);
}

/// History-only rows (clean-up, AppX batch) report a ledger that cannot be written.
#[test]
fn history_row_failure_is_reported() {
    let dir = std::env::temp_dir().join(format!("wb_hist_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // A directory is not a database file: opening it fails.
    assert!(!record_history_row(&dir, |l| l.record_change("c", "CleanTargets:Execute", "1", "2")));
    let db = dir.join("ledger.db");
    assert!(record_history_row(&db, |l| l.record_change("c", "CleanTargets:Execute", "1", "2")));
    assert_eq!(StateLedger::new(&db).unwrap().count_history().unwrap(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
