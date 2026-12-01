//! Instant Mode: changes take effect without a restart, the rest is labelled and skipped.

use std::sync::Arc;
use std::time::{Duration, Instant};

use winblast0::app::{AppState, EngineMode};
use winblast0::core::backend::{SandboxEnv, SandboxOp};
use winblast0::core::live_effect::{live_steps, takes_effect, LiveStep, TakesEffect};
use winblast0::core::risk::load_embedded_rules;
use winblast0::scanner::TweakState;

fn wait(state: &mut AppState, what: &str, mut ok: impl FnMut(&AppState) -> bool) {
    let start = Instant::now();
    loop {
        state.drain_worker_events();
        if ok(state) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "{what}: {:?}", state.status_message);
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn instant_app() -> (Arc<SandboxEnv>, AppState) {
    let sbx = SandboxEnv::new();
    sbx.seed_all_tweaks(&load_embedded_rules());
    let sbx = Arc::new(sbx);
    let mut state = AppState::new_with_backend(sbx.clone());
    state.start_scan();
    wait(&mut state, "scan", |s| !s.is_scanning && !s.scan_results.is_empty());
    state.toggle_engine_mode();
    assert_eq!(state.engine_mode, EngineMode::Instant);
    (sbx, state)
}

fn steps(sbx: &SandboxEnv) -> Vec<LiveStep> {
    let st = sbx.inner.read().unwrap();
    st.ops
        .iter()
        .filter_map(|o| match o {
            SandboxOp::Live(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

fn count(sbx: &SandboxEnv, op: &SandboxOp) -> usize {
    sbx.inner.read().unwrap().ops.iter().filter(|o| *o == op).count()
}

fn click(state: &mut AppState, id: &str) {
    state.handle_switch_click(id.into());
    wait(state, id, |s| !s.in_flight_tweaks.contains(id));
}

fn is_on(state: &AppState, id: &str) -> bool {
    state.get_tweak_scan(id).unwrap().current_state == TweakState::AlreadyOptimized
}

#[test]
fn mouse_change_and_its_undo_reach_windows_at_once() {
    let (sbx, mut state) = instant_app();
    let id = "disable_mouse_acceleration";
    click(&mut state, id);
    assert!(is_on(&state, id));
    let first = steps(&sbx);
    assert!(matches!(first.last(), Some(LiveStep::Mouse([_, _, 0]))), "{first:?}");
    click(&mut state, id);
    assert!(!is_on(&state, id));
    let both = steps(&sbx);
    assert!(matches!(both.last(), Some(LiveStep::Mouse([_, _, s])) if *s != 0), "{both:?}");
    assert!(count(&sbx, &SandboxOp::SettingsBroadcast) >= 2);
    assert_eq!(count(&sbx, &SandboxOp::ExplorerRestarted), 0);
}

#[test]
fn restart_only_tweaks_are_labelled_and_skipped_both_ways() {
    let (sbx, mut state) = instant_app();
    for id in ["disable_hpet_synthetic_timer", "disable_cdp_service"] {
        assert!(state.instant_skips(id));
        assert!(state.restart_label(id).is_some());
        let before = sbx.inner.read().unwrap().ops.len();
        state.handle_switch_click(id.into());
        assert!(state.in_flight_tweaks.is_empty());
        assert_eq!(sbx.inner.read().unwrap().ops.len(), before);
        assert!(state.status_message.contains("Instant Mode skips it"), "{}", state.status_message);
    }
    assert!(!state.instant_skips("menu_show_delay"));
    assert!(state.restart_label("menu_show_delay").is_none());
    // Normal Mode keeps the label and changes it.
    state.toggle_engine_mode();
    assert!(!state.instant_skips("disable_hpet_synthetic_timer"));
    assert!(state.restart_label("disable_hpet_synthetic_timer").is_some());
    state.handle_switch_click("disable_hpet_synthetic_timer".into());
    state.apply_selected();
    wait(&mut state, "normal", |s| !s.is_applying && !s.is_scanning && is_on(s, "disable_hpet_synthetic_timer"));
    // Once on, Instant Mode does not undo it either.
    state.toggle_engine_mode();
    state.handle_switch_click("disable_hpet_synthetic_timer".into());
    assert!(state.in_flight_tweaks.is_empty() && is_on(&state, "disable_hpet_synthetic_timer"));
}

#[test]
fn batch_applies_the_live_ones_and_says_how_many_it_skipped() {
    let (sbx, mut state) = instant_app();
    state.selected_tweaks.extend(["menu_show_delay".to_string(), "disable_hpet_synthetic_timer".to_string()]);
    state.apply_selected();
    wait(&mut state, "batch", |s| !s.is_applying && !s.is_scanning && is_on(s, "menu_show_delay"));
    wait(&mut state, "note", |s| s.status_message.contains("1 tweaks skipped"));
    assert!(!is_on(&state, "disable_hpet_synthetic_timer"));
    assert!(steps(&sbx).contains(&LiveStep::MenuShowDelay(0)));

    state.selected_tweaks.insert("disable_hpet_synthetic_timer".into());
    state.apply_selected();
    assert!(!state.is_applying);
    assert!(state.status_message.contains("1 tweaks skipped"));
}

#[test]
fn auto_tune_skips_them_in_instant_mode() {
    use winblast0::tools::automation::{create_auto_tune_plan, AutoTuneProfile};
    let (_sbx, mut state) = instant_app();
    let profile = AutoTuneProfile::GamingLowLatency;
    let before: Vec<_> =
        state.scan_results.iter().map(|r| (r.tweak_id.clone(), r.current_state.clone())).collect();
    let plan = create_auto_tune_plan(&state.tweaks, profile).recommended_tweak_ids;
    assert!(plan.iter().any(|id| state.instant_skips(id)), "nothing to skip in the plan");
    state.execute_auto_tune_profile(profile);
    wait(&mut state, "auto tune", |s| {
        s.auto_tune_result.is_some() && !s.is_scanning && s.status_message.contains("tweaks skipped")
    });
    for (id, was) in before.iter().filter(|(id, _)| plan.contains(id) && state.instant_skips(id)) {
        let now = &state.get_tweak_scan(id).unwrap().current_state;
        // Another planned tweak may write the same value, so only a pure "off" must stay off.
        if *was == TweakState::NotOptimized && id == "network_throttling_disable" {
            assert_eq!(now, was, "{id}");
        }
    }
    assert!(plan.iter().any(|id| !state.instant_skips(id) && is_on(&state, id)));
}

#[test]
fn explorer_restarts_once_for_several_changes_and_not_while_copying() {
    let (sbx, mut state) = instant_app();
    click(&mut state, "explorer_power_user_defaults");
    click(&mut state, "disable_mouse_shadow");
    wait(&mut state, "explorer", |_| count(&sbx, &SandboxOp::ExplorerRestarted) > 0);
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(count(&sbx, &SandboxOp::ExplorerRestarted), 1);

    sbx.inner.write().unwrap().explorer_copying = true;
    click(&mut state, "disable_mouse_shadow");
    wait(&mut state, "busy", |s| s.status_message.contains("copying files"));
    assert_eq!(count(&sbx, &SandboxOp::ExplorerRestarted), 1);
}

#[test]
fn a_service_that_does_not_stop_is_reported_and_labelled() {
    let (sbx, mut state) = instant_app();
    sbx.inner.write().unwrap().stubborn_services.insert("diagtrack".into());
    click(&mut state, "disable_diagtrack");
    wait(&mut state, "label", |s| s.restart_pending.contains("disable_diagtrack"));
    assert!(state.restart_label("disable_diagtrack").is_some());
    assert!(state.status_message.contains("only after a restart"), "{}", state.status_message);
    click(&mut state, "disable_diagtrack");
    wait(&mut state, "label gone", |s| !s.restart_pending.contains("disable_diagtrack"));
}

#[test]
fn the_steps_name_what_the_tweaks_change() {
    let sbx = SandboxEnv::new();
    let rules = load_embedded_rules();
    sbx.seed_all_tweaks(&rules);
    let of = |id: &str| live_steps(rules.iter().find(|t| t.id == id).unwrap(), &sbx);
    assert_eq!(of("auto_end_tasks").len(), 2);
    assert_eq!(of("disable_sticky_keys").len(), 3);
    assert_eq!(of("disable_visual_effects_userpreferencesmask_bits").len(), 8);
    let ttl = of("optimize_default_ttl");
    assert!(matches!(ttl[..], [LiveStep::Ipv4 { key: "defaultcurhoplimit", .. }]), "{ttl:?}");
    assert!(of("disable_telemetry_scheduled_tasks").is_empty());
    assert_eq!(takes_effect("not_in_the_catalog"), TakesEffect::Restart);
}
