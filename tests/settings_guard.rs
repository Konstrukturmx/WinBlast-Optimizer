//! Settings Guard (2.0 M3): after Windows (or another program) puts back the old value of an
//! applied tweak, the next scan reports it; Restore applies it again and Ignore leaves it.
//! Sandbox only.

use std::sync::Arc;
use std::time::{Duration, Instant};

use winblast0::app::AppState;
use winblast0::backend::{SandboxEnv, SystemBackend};
use winblast0::core::risk::{load_embedded_rules, TweakAction};
use winblast0::scanner::TweakState;

const ID: &str = "disable_taskbar_task_view";

fn drain_until(state: &mut AppState, what: &str, mut pred: impl FnMut(&AppState) -> bool) {
    let start = Instant::now();
    loop {
        state.drain_worker_events();
        if pred(state) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(30), "timed out waiting for {what} ({:?})", state.status_message);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn scan(state: &mut AppState) {
    state.start_scan();
    drain_until(state, "scan", |s| !s.is_scanning && !s.scan_results.is_empty());
}

fn guard_settled(state: &mut AppState, want: usize) {
    drain_until(state, "guard check", |s| s.guard_resets.len() == want);
}

fn state_of(state: &AppState) -> TweakState {
    state.scan_results.iter().find(|r| r.tweak_id == ID).unwrap().current_state.clone()
}

#[test]
fn a_reset_setting_is_found_restored_and_can_be_ignored() {
    let tweaks = load_embedded_rules();
    let tweak = tweaks.iter().find(|t| t.id == ID).unwrap();
    let TweakAction::RegistryDword { hive, path, name, .. } = &tweak.actions[0] else {
        panic!("{ID} starts with a DWORD action");
    };
    let sbx = SandboxEnv::new();
    sbx.seed_all_tweaks(&tweaks);
    let windows_value = sbx.reg_get_raw(hive, path, name);

    let mut state = AppState::new_with_backend(Arc::new(sbx.clone()));
    scan(&mut state);
    assert!(state.guard_resets.is_empty(), "nothing applied yet");

    // Apply through the normal batch path.
    state.selected_tweaks.insert(ID.to_string());
    state.apply_selected();
    drain_until(&mut state, "apply", |s| !s.is_applying);
    scan(&mut state);
    assert_eq!(state_of(&state), TweakState::AlreadyOptimized);
    guard_settled(&mut state, 0);

    // "Windows" puts its value back behind WinBlast's back.
    match &windows_value {
        Some(raw) => sbx.reg_set_raw(hive, path, name, raw).unwrap(),
        None => sbx.reg_delete_value(hive, path, name).unwrap(),
    }
    scan(&mut state);
    assert_ne!(state_of(&state), TweakState::AlreadyOptimized);
    guard_settled(&mut state, 1);
    assert_eq!(state.guard_resets, [ID.to_string()]);

    // Ignore: hidden now and after the next scan.
    state.guard_ignore();
    assert!(state.guard_resets.is_empty());
    scan(&mut state);
    std::thread::sleep(Duration::from_millis(200));
    state.drain_worker_events();
    assert!(state.guard_resets.is_empty(), "ignored stays ignored");
    assert!(state.guard_ignored.contains(ID));

    // Back in the list once ignoring is undone, then Restore applies it again.
    state.guard_ignored.clear();
    scan(&mut state);
    guard_settled(&mut state, 1);
    state.guard_restore();
    drain_until(&mut state, "restore", |s| !s.is_applying);
    scan(&mut state);
    assert_eq!(state_of(&state), TweakState::AlreadyOptimized, "Restore applied it again");
    guard_settled(&mut state, 0);
}
