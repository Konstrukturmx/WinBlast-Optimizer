//! One test per bug found in the 2026-12 scan of the whole program. Sandbox only.

use std::sync::Arc;
use std::time::{Duration, Instant};

use winblast0::app::{read_active_scheme_prior, record_history_row, AppState, EngineMode, StagedTransition};
use winblast0::backup::state_ledger::StateLedger;
use winblast0::backend::{SandboxEnv, SystemBackend};
use winblast0::core::risk::{load_embedded_rules, TweakAction, TweakDefinition};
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

// ---- 2026-12-16 logic review ----

/// A task restore that fails is only passed over when a full listing confirms the task is gone;
/// an unreadable single read (access denied, COM error) is not proof of that.
#[test]
fn a_failed_task_restore_is_not_hidden_by_an_unreadable_read() {
    let pb = probe_backend::ProbeBackend { inner: SandboxEnv::new(), task_read_fails: true, service_unreadable: false };
    pb.inner.inner.write().unwrap().tasks.insert("wb\\task".into(), false);
    let l = StateLedger::in_memory().unwrap();
    l.record_change("t", "ScheduledTask:\\Wb\\Task", "true", "false").unwrap();
    pb.inner.inner.write().unwrap().inject_next_error = Some("access denied".into());
    assert!(undo_tweak_with("t", &l, &pb).is_err());
    assert_eq!(pb.inner.get_task_enabled("\\Wb\\Task"), Some(false));
    assert!(l.get_history().unwrap().iter().all(|e| !e.rolled_back), "the row stays undoable");

    // Really gone (absent from the full listing too): nothing to restore.
    pb.inner.inner.write().unwrap().tasks.clear();
    assert_eq!(undo_tweak_with("t", &l, &pb).unwrap(), Some(1));
}

/// Same for services: only a confirmed "not installed" passes a failed restore.
#[test]
fn a_failed_service_restore_is_not_hidden_by_an_unreadable_read() {
    let pb = probe_backend::ProbeBackend { inner: SandboxEnv::new(), task_read_fails: false, service_unreadable: true };
    pb.inner.inner.write().unwrap().services.insert("wbsvc".into(), 4);
    let l = StateLedger::in_memory().unwrap();
    l.record_change("t", "ServiceState:WbSvc", "3", "4").unwrap();
    pb.inner.inner.write().unwrap().inject_next_error = Some("access denied".into());
    assert!(undo_tweak_with("t", &l, &pb).is_err());
    assert_eq!(pb.inner.get_service_start_type("WbSvc"), Some(4));
    assert!(l.get_history().unwrap().iter().all(|e| !e.rolled_back));
}

/// A second Undo with a stale copy of the row (two clicks, two windows) must not restore the
/// prior again over what the user set since.
#[test]
fn a_stale_row_copy_is_not_rolled_back_twice() {
    let sbx = SandboxEnv::new();
    let l = StateLedger::in_memory().unwrap();
    sbx.reg_set_dword("HKCU", "Software\\WbTest", "D", 2).unwrap();
    l.record_change("t", "RegistryDword:HKCU\\Software\\WbTest|D", "1", "2").unwrap();
    let stale = l.get_history().unwrap().remove(0);
    rollback_entry_with(&stale, &l, &sbx).unwrap();
    assert_eq!(sbx.reg_get_dword("HKCU", "Software\\WbTest", "D"), Some(1));
    sbx.reg_set_dword("HKCU", "Software\\WbTest", "D", 5).unwrap();
    assert!(!stale.rolled_back);
    rollback_entry_with(&stale, &l, &sbx).unwrap();
    assert_eq!(sbx.reg_get_dword("HKCU", "Software\\WbTest", "D"), Some(5), "the prior was replayed");

    // A row that is no longer in the history is refused, not replayed.
    l.clear_history().unwrap();
    assert!(rollback_entry_with(&stale, &l, &sbx).is_err());
    assert_eq!(sbx.reg_get_dword("HKCU", "Software\\WbTest", "D"), Some(5));
}

fn single_action_tweak(id: &str, action: TweakAction) -> TweakDefinition {
    let rules = load_embedded_rules();
    let mut t = rules.iter().find(|t| t.id == "disable_mouse_acceleration").unwrap().clone();
    t.id = id.into();
    t.actions = vec![action];
    t
}

/// A failed AppX removal leaves no history row: undo cannot restore it, and it may not have
/// happened.
#[test]
fn a_failed_appx_removal_leaves_no_row() {
    let sbx = SandboxEnv::new();
    let l = StateLedger::in_memory().unwrap();
    let t = single_action_tweak(
        "wb_appx",
        TweakAction::AppXPackage { package_family: "Microsoft.BingWeather_8wekyb3d8bbwe".into() },
    );
    sbx.inner.write().unwrap().inject_next_error = Some("removal failed".into());
    assert!(apply_tweak_with(&t, &l, &sbx).is_err());
    assert_eq!(l.count_history().unwrap(), 0, "{:?}", l.get_history().unwrap());
    assert_eq!(l.pending_count().unwrap(), 0);
}

/// The DWORD writer keeps a numeric `REG_SZ` a `REG_SZ`, so a `REG_SZ` "1" already is what
/// apply would write for target 1: nothing is written or recorded. A different number is
/// rewritten in place and Undo brings back the exact string.
#[test]
fn a_numeric_string_value_keeps_its_type() {
    let sbx = SandboxEnv::new();
    let l = StateLedger::in_memory().unwrap();
    let (key, name) = ("Software\\WbTest", "S");
    sbx.reg_set_string_literal("HKCU", key, name, "1", false).unwrap();
    let t = single_action_tweak(
        "wb_sz",
        TweakAction::RegistryDword {
            hive: "HKCU".into(),
            path: key.into(),
            name: name.into(),
            optimized_value: 1,
            default_value: 0,
            only_if_key_exists: false,
            absent_is_default: false,
        },
    );
    let at_target = sbx.reg_get_raw("HKCU", key, name);
    assert_eq!(apply_tweak_with(&t, &l, &sbx).unwrap(), 0);
    assert_eq!(l.count_history().unwrap(), 0);
    assert_eq!(sbx.reg_get_raw("HKCU", key, name), at_target);

    sbx.reg_set_string_literal("HKCU", key, name, "7", false).unwrap();
    let before = sbx.reg_get_raw("HKCU", key, name);
    assert_eq!(apply_tweak_with(&t, &l, &sbx).unwrap(), 1);
    assert_eq!(sbx.reg_get_raw("HKCU", key, name).map(|r| r.reg_type), Some(1));
    assert_eq!(undo_tweak_with("wb_sz", &l, &sbx).unwrap(), Some(1));
    assert_eq!(sbx.reg_get_raw("HKCU", key, name), before);
}

/// Priors are parsed as the apply side writes them; anything else is refused instead of
/// becoming "off" (or MSI priority 2).
#[test]
fn malformed_flag_priors_are_refused() {
    let sbx = SandboxEnv::new();
    let l = StateLedger::in_memory().unwrap();
    let gpu = sbx.inner.read().unwrap().gpus[0].clone();
    let msi = format!("GpuMsi:{}", gpu.pnp_instance_id);
    let bad = [
        ("PowerCfg:Hibernation", "maybe"),
        ("PowerCfg:UsbPowerSaving", "1"),
        ("SystemProtection:C:", "yes"),
        ("GpuHags:HwSchMode", "enabledx"),
        ("GpuMpo:OverlayTestMode", ""),
        (msi.as_str(), "true|high"),
        (msi.as_str(), "true"),
    ];
    for (i, (action, orig)) in bad.iter().enumerate() {
        let id = format!("bad{i}");
        l.record_change(&id, action, orig, "x").unwrap();
        assert!(undo_tweak_with(&id, &l, &sbx).is_err(), "{action} '{orig}' was accepted");
    }
    assert!(l.get_history().unwrap().iter().all(|e| !e.rolled_back));
    let after = sbx.inner.read().unwrap().gpus[0].clone();
    assert_eq!((after.msi_enabled, after.interrupt_priority), (gpu.msi_enabled, gpu.interrupt_priority));

    // What the apply side writes still restores.
    for (i, (action, orig)) in [
        ("PowerCfg:Hibernation", "enabled"),
        ("SystemProtection:C:", "on"),
        ("GpuHags:HwSchMode", "true"),
    ]
    .iter()
    .enumerate()
    {
        let id = format!("good{i}");
        l.record_change(&id, action, orig, "x").unwrap();
        assert_eq!(undo_tweak_with(&id, &l, &sbx).unwrap(), Some(1), "{action} '{orig}'");
    }
    assert_eq!(sbx.system_protection(), Some(true));
    assert!(sbx.is_hags_enabled());
}

// ---- wrapper whose reads fail like the real system can ----

/// `SandboxEnv` whose single-task read and service read fail (access denied, a COM error)
/// while the system itself is unchanged, as the real backend can.
mod probe_backend {
    use winblast0::backup::restore_point::RestorePoint;
    use winblast0::backend::{MetricsSampler, SandboxEnv, SystemBackend};
    use winblast0::core::error::Result as BlastResult;
    use winblast0::core::os_detect::WindowsInfo;
    use winblast0::core::reg_helpers::{RegRawSnapshot, RegStringValue, RegTreeSnapshot};
    use winblast0::core::risk::{FeatureInstallState, OptionalFeatureKind};
    use winblast0::hardware::cpu::CpuInfo;
    use winblast0::hardware::gpu::DetectedGpu;
    use winblast0::hardware::latency::LatencySnapshot;
    use winblast0::hardware::net_latency::LatencyBenchmarkSnapshot;
    use winblast0::hardware::parking::CoreParkingState;
    use winblast0::hardware::power::{HibernationStatus, PowerSchemeInfo};
    use winblast0::hardware::sys_inventory::PlatformSecurityInfo;
    use winblast0::scanner::appx_scanner::AppxCache;
    use winblast0::scanner::service_scanner::ServiceStart;
    use winblast0::scanner::task_scanner::TaskCache;
    use winblast0::tools::cleaner::{CleanExecutionReport, CleanTargetKind, CleanTargetScan};
    use winblast0::tools::features_apps::{InstalledAppxPackage, WindowsOptionalFeature};
    use winblast0::tools::startup::{LiveScheduledTaskInfo, LiveServiceInfo, StartupEntry};

    pub struct ProbeBackend {
        pub inner: SandboxEnv,
        pub task_read_fails: bool,
        pub service_unreadable: bool,
    }

    impl SystemBackend for ProbeBackend {
        fn is_elevated(&self) -> bool {
            self.inner.is_elevated()
        }
        fn detect_os(&self) -> BlastResult<WindowsInfo> {
            self.inner.detect_os()
        }
        fn default_ledger_path(&self) -> std::path::PathBuf {
            self.inner.default_ledger_path()
        }
        fn default_profile_path(&self) -> std::path::PathBuf {
            self.inner.default_profile_path()
        }
        fn reg_get_dword(&self, h: &str, p: &str, n: &str) -> Option<u32> {
            self.inner.reg_get_dword(h, p, n)
        }
        fn reg_set_dword(&self, h: &str, p: &str, n: &str, v: u32) -> BlastResult<()> {
            self.inner.reg_set_dword(h, p, n, v)
        }
        fn reg_delete_value(&self, h: &str, p: &str, n: &str) -> BlastResult<()> {
            self.inner.reg_delete_value(h, p, n)
        }
        fn reg_get_string(
            &self,
            h: &str,
            p: &str,
            n: &str,
            gv: Option<&str>,
        ) -> Option<RegStringValue> {
            self.inner.reg_get_string(h, p, n, gv)
        }
        fn reg_set_string(
            &self,
            h: &str,
            p: &str,
            n: &str,
            v: &str,
            e: bool,
            gv: Option<&str>,
        ) -> BlastResult<()> {
            self.inner.reg_set_string(h, p, n, v, e, gv)
        }
        fn reg_get_binary(&self, h: &str, p: &str, n: &str) -> Option<Vec<u8>> {
            self.inner.reg_get_binary(h, p, n)
        }
        fn reg_set_binary(&self, h: &str, p: &str, n: &str, b: &[u8]) -> BlastResult<()> {
            self.inner.reg_set_binary(h, p, n, b)
        }
        fn reg_get_raw(&self, h: &str, p: &str, n: &str) -> Option<RegRawSnapshot> {
            self.inner.reg_get_raw(h, p, n)
        }
        fn reg_set_raw(&self, h: &str, p: &str, n: &str, r: &RegRawSnapshot) -> BlastResult<()> {
            self.inner.reg_set_raw(h, p, n, r)
        }
        fn reg_key_exists(&self, h: &str, p: &str) -> bool {
            self.inner.reg_key_exists(h, p)
        }
        fn reg_snapshot_tree(&self, h: &str, p: &str) -> BlastResult<Option<RegTreeSnapshot>> {
            self.inner.reg_snapshot_tree(h, p)
        }
        fn reg_delete_tree(&self, h: &str, p: &str) -> BlastResult<()> {
            self.inner.reg_delete_tree(h, p)
        }
        fn reg_restore_tree(&self, h: &str, p: &str, s: &RegTreeSnapshot) -> BlastResult<()> {
            self.inner.reg_restore_tree(h, p, s)
        }
        fn total_physical_ram_kb(&self) -> u64 {
            self.inner.total_physical_ram_kb()
        }
        fn logical_core_count(&self) -> u32 {
            self.inner.logical_core_count()
        }
        fn detect_platform_security(&self) -> PlatformSecurityInfo {
            self.inner.detect_platform_security()
        }
        fn get_active_power_scheme(&self) -> BlastResult<String> {
            self.inner.get_active_power_scheme()
        }
        fn list_power_schemes(&self) -> Vec<PowerSchemeInfo> {
            self.inner.list_power_schemes()
        }
        fn set_active_power_scheme(&self, s: &str) -> BlastResult<()> {
            self.inner.set_active_power_scheme(s)
        }
        fn create_and_activate_performance_plan(&self) -> BlastResult<String> {
            self.inner.create_and_activate_performance_plan()
        }
        fn read_power_setting_index(
            &self,
            sc: Option<&str>,
            sg: &str,
            st: &str,
        ) -> BlastResult<(u32, u32)> {
            self.inner.read_power_setting_index(sc, sg, st)
        }
        fn read_power_setting_exact(
            &self,
            sc: Option<&str>,
            sg: &str,
            st: &str,
        ) -> BlastResult<(Option<u32>, Option<u32>)> {
            self.inner.read_power_setting_exact(sc, sg, st)
        }
        fn write_power_setting_index(
            &self,
            sc: Option<&str>,
            sg: &str,
            st: &str,
            ac: Option<u32>,
            dc: Option<u32>,
            uh: bool,
        ) -> BlastResult<()> {
            self.inner.write_power_setting_index(sc, sg, st, ac, dc, uh)
        }
        fn query_hibernation_status(&self) -> HibernationStatus {
            self.inner.query_hibernation_status()
        }
        fn set_hibernation_enabled(&self, e: bool) -> BlastResult<HibernationStatus> {
            self.inner.set_hibernation_enabled(e)
        }
        fn set_usb_root_hub_power_saving(&self, d: bool) -> BlastResult<usize> {
            self.inner.set_usb_root_hub_power_saving(d)
        }
        fn get_service_start_type(&self, s: &str) -> Option<u32> {
            if self.service_unreadable {
                return None;
            }
            self.inner.get_service_start_type(s)
        }
        fn probe_service_start(&self, s: &str) -> ServiceStart {
            match (self.service_unreadable, self.inner.get_service_start_type(s)) {
                (_, Some(v)) if !self.service_unreadable => ServiceStart::Start(v),
                (true, _) => ServiceStart::Unreadable("access denied".into()),
                _ => ServiceStart::NotInstalled,
            }
        }
        fn set_service_start_type(&self, s: &str, st: u32) -> BlastResult<()> {
            self.inner.set_service_start_type(s, st)
        }
        fn load_task_cache(&self) -> TaskCache {
            self.inner.load_task_cache()
        }
        fn get_task_enabled(&self, p: &str) -> Option<bool> {
            if self.task_read_fails {
                return None;
            }
            self.inner.get_task_enabled(p)
        }
        fn set_scheduled_task_enabled(&self, p: &str, e: bool) -> BlastResult<()> {
            self.inner.set_scheduled_task_enabled(p, e)
        }
        fn load_appx_cache(&self) -> AppxCache {
            self.inner.load_appx_cache()
        }
        fn remove_appx_package(&self, p: &str) -> BlastResult<()> {
            self.inner.remove_appx_package(p)
        }
        fn read_hosts_file(&self) -> Option<String> {
            self.inner.read_hosts_file()
        }
        fn write_hosts_file(&self, c: &str) -> BlastResult<()> {
            self.inner.write_hosts_file(c)
        }
        fn block_telemetry_hosts(&self, h: &[&str]) -> BlastResult<usize> {
            self.inner.block_telemetry_hosts(h)
        }
        fn list_restore_points(&self) -> BlastResult<Vec<RestorePoint>> {
            self.inner.list_restore_points()
        }
        fn create_restore_point(&self, d: &str) -> BlastResult<()> {
            self.inner.create_restore_point(d)
        }
        fn detect_cpu(&self) -> CpuInfo {
            self.inner.detect_cpu()
        }
        fn detect_gpus(&self) -> Vec<DetectedGpu> {
            self.inner.detect_gpus()
        }
        fn set_gpu_msi_mode(&self, id: &str, e: bool, pr: u32) -> std::io::Result<()> {
            self.inner.set_gpu_msi_mode(id, e, pr)
        }
        fn is_hags_enabled(&self) -> bool {
            self.inner.is_hags_enabled()
        }
        fn set_hags(&self, e: bool) -> std::io::Result<()> {
            self.inner.set_hags(e)
        }
        fn is_mpo_disabled(&self) -> bool {
            self.inner.is_mpo_disabled()
        }
        fn set_mpo_disabled(&self, d: bool) -> std::io::Result<()> {
            self.inner.set_mpo_disabled(d)
        }
        fn detect_core_parking(&self) -> CoreParkingState {
            self.inner.detect_core_parking()
        }
        fn unpark_all_cores(&self) -> BlastResult<()> {
            self.inner.unpark_all_cores()
        }
        fn restore_stock_parking(&self) -> BlastResult<()> {
            self.inner.restore_stock_parking()
        }
        fn capture_latency(&self) -> LatencySnapshot {
            self.inner.capture_latency()
        }
        fn boot_records(&self) -> Vec<winblast0::tools::prove::BootRecord> {
            self.inner.boot_records()
        }
        fn run_latency_benchmark(&self, s: &str) -> LatencyBenchmarkSnapshot {
            self.inner.run_latency_benchmark(s)
        }
        fn create_metrics_sampler(&self, m: usize) -> Box<dyn MetricsSampler> {
            self.inner.create_metrics_sampler(m)
        }
        fn scan_clean_targets(&self) -> Vec<CleanTargetScan> {
            self.inner.scan_clean_targets()
        }
        fn execute_clean_targets(&self, k: &[CleanTargetKind]) -> BlastResult<CleanExecutionReport> {
            self.inner.execute_clean_targets(k)
        }
        fn list_installed_appx_detailed(&self) -> Vec<InstalledAppxPackage> {
            self.inner.list_installed_appx_detailed()
        }
        fn remove_appx_batch(&self, f: &[String], rp: bool) -> BlastResult<usize> {
            self.inner.remove_appx_batch(f, rp)
        }
        fn list_optional_features(&self) -> BlastResult<Vec<WindowsOptionalFeature>> {
            self.inner.list_optional_features()
        }
        fn set_optional_feature(
            &self,
            n: &str,
            k: OptionalFeatureKind,
            e: bool,
        ) -> BlastResult<FeatureInstallState> {
            self.inner.set_optional_feature(n, k, e)
        }
        fn check_onedrive_kfm_active(&self) -> Option<String> {
            self.inner.check_onedrive_kfm_active()
        }
        fn uninstall_onedrive_safe(&self) -> BlastResult<String> {
            self.inner.uninstall_onedrive_safe()
        }
        fn remove_edge_preserve_webview2(&self) -> BlastResult<String> {
            self.inner.remove_edge_preserve_webview2()
        }
        fn winget_install_package(&self, p: &str) -> BlastResult<String> {
            self.inner.winget_install_package(p)
        }
        fn list_startup_entries(&self) -> BlastResult<Vec<StartupEntry>> {
            self.inner.list_startup_entries()
        }
        fn set_startup_entry_enabled(&self, e: &StartupEntry, en: bool) -> BlastResult<()> {
            self.inner.set_startup_entry_enabled(e, en)
        }
        fn set_startup_entry_enabled_by_id(&self, id: &str, en: bool) -> BlastResult<()> {
            self.inner.set_startup_entry_enabled_by_id(id, en)
        }
        fn list_live_services(&self) -> BlastResult<Vec<LiveServiceInfo>> {
            self.inner.list_live_services()
        }
        fn list_live_tasks(&self) -> Vec<LiveScheduledTaskInfo> {
            self.inner.list_live_tasks()
        }
        fn run_scheduled_task(&self, p: &str) -> BlastResult<()> {
            self.inner.run_scheduled_task(p)
        }
        fn restart_explorer_safely(&self) -> BlastResult<String> {
            self.inner.restart_explorer_safely()
        }
        fn broadcast_shell_settings_changed(&self) {
            self.inner.broadcast_shell_settings_changed()
        }
        fn request_system_reboot(&self) -> BlastResult<()> {
            self.inner.request_system_reboot()
        }
    }
}
