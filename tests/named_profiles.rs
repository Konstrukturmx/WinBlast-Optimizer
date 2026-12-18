//! 2.0 named profiles: save, rename, delete, and switch A → B through the ledger. A switch
//! undoes only what an earlier switch applied, never the user's own changes. Sandbox only.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winblast0::app::profiles::{ModeChoice, ProfilesPage};
use winblast0::app::AppState;
use winblast0::backend::{SandboxEnv, SystemBackend};
use winblast0::backup::named_profiles::{path_next_to, ProfileStore};
use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::risk::{load_embedded_rules, TweakAction};
use winblast0::core::tweak_explain::impact;
use winblast0::modes::thermal_modes::ThermalMode;
use winblast0::scanner::TweakState;
use winblast0::tools::automation::fits_a_profile;

fn scanned(sbx: &Arc<SandboxEnv>, laptop: bool) -> AppState {
    let mut s = AppState::new_with_backend(sbx.clone());
    s.laptop_override = Some(laptop);
    s.start_scan();
    settle(&mut s);
    s
}

fn new_sandbox() -> Arc<SandboxEnv> {
    let sbx = Arc::new(SandboxEnv::new());
    sbx.seed_all_tweaks(&load_embedded_rules());
    sbx
}

/// Drain worker events until no switch, apply or scan is running.
fn settle(s: &mut AppState) {
    let start = Instant::now();
    loop {
        s.drain_worker_events();
        if !s.is_scanning && !s.is_applying && !s.profiles.switching && !s.scan_results.is_empty() {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn in_effect(sbx: &SandboxEnv, s: &AppState, id: &str) -> bool {
    let t = s.tweaks.iter().find(|t| t.id == id).unwrap();
    let os = sbx.detect_os().unwrap();
    winblast0::scanner::scan_single_tweak_with(sbx, t, os.build_number, &os.edition).current_state == TweakState::AlreadyOptimized
}

/// Plain registry tweaks a profile may hold in Easy mode, not in effect, adding no heat, each
/// writing values no other picked tweak writes.
fn simple_tweaks(s: &AppState, n: usize) -> Vec<String> {
    let mut used = HashSet::new();
    let mut out = Vec::new();
    for t in s.tweaks.iter() {
        if t.is_expert() || !t.easy_mode_included || !fits_a_profile(t) || impact(&t.id).heat > 0 || !t.conflicts_with.is_empty() {
            continue;
        }
        if !t.actions.iter().all(|a| matches!(a, TweakAction::RegistryDword { .. })) || !t.prerequisites.is_empty() {
            continue;
        }
        if s.get_tweak_scan(&t.id).is_none_or(|r| r.current_state != TweakState::NotOptimized) {
            continue;
        }
        let targets: Vec<String> = t
            .actions
            .iter()
            .filter_map(|a| match a {
                TweakAction::RegistryDword { hive, path, name, .. } => Some(format!("{hive}\\{path}\\{name}").to_lowercase()),
                _ => None,
            })
            .collect();
        if targets.iter().any(|k| used.contains(k)) {
            continue;
        }
        used.extend(targets);
        out.push(t.id.clone());
        if out.len() == n {
            break;
        }
    }
    assert_eq!(out.len(), n, "enough simple tweaks in the catalog");
    out
}

fn add(s: &mut AppState, name: &str, ids: &[String]) -> String {
    s.profiles.store.add(name.into(), ids.to_vec(), None, None)
}

#[test]
fn save_rename_and_delete_from_the_window() {
    let sbx = new_sandbox();
    let mut s = scanned(&sbx, false);
    let ids = simple_tweaks(&s, 2);
    // Starting profiles show the preset's name until renamed.
    assert_eq!(s.tray_profiles().len(), 2);
    assert!(s.tray_profiles().iter().all(|e| !e.name.is_empty() && !e.active));

    s.selected_tweaks.extend(ids.iter().cloned());
    s.profiles.name_input = "  Work ".into();
    let id = s.save_selection_as_profile().expect("saved");
    assert_eq!(s.profiles.store.get(&id).unwrap().name, "Work");
    assert_eq!(s.profiles.store.get(&id).unwrap().tweak_ids.len(), 2);
    assert!(s.profiles.name_input.is_empty());

    // Same name in another case is refused; nothing is added.
    s.profiles.name_input = "work".into();
    assert!(s.save_selection_as_profile().is_none());
    assert!(!s.profiles.note.is_empty());
    assert_eq!(s.profiles.store.profiles.len(), 3);

    // Written to the file next to the undo history and read back.
    let file = path_next_to(&s.profile_path);
    let back = ProfileStore::load(&file).unwrap().unwrap();
    assert_eq!(back.profiles.len(), 3);

    s.profiles.name_input = "Office".into();
    assert!(s.rename_profile(&id));
    assert_eq!(ProfilesPage::load(&s.profile_path).store.get(&id).unwrap().name, "Office");

    s.profiles.store.active = Some(id.clone());
    assert!(s.delete_profile(&id));
    let back = ProfilesPage::load(&s.profile_path).store;
    assert!(back.get(&id).is_none());
    assert_eq!(back.active, None);
    assert!(!s.delete_profile(&id), "already gone");
}

#[test]
fn switching_a_to_b_undoes_only_what_a_applied() {
    let sbx = new_sandbox();
    let mut s = scanned(&sbx, false);
    let ids = simple_tweaks(&s, 4);
    let (a1, a2, user, b1) = (&ids[0], &ids[1], &ids[2], &ids[3]);

    // The user applies one tweak in the usual way.
    s.selected_tweaks.insert(user.clone());
    s.apply_selected();
    settle(&mut s);
    s.force_scan();
    settle(&mut s);
    assert!(in_effect(&sbx, &s, user));

    let a = add(&mut s, "A", &[a1.clone(), a2.clone(), user.clone()]);
    let b = add(&mut s, "B", std::slice::from_ref(b1));

    // A: the user's tweak is already in effect, so A neither applies nor owns it.
    assert!(s.request_profile_switch(&a), "changes tweaks: needs the confirmation");
    let plan = s.profiles.pending.clone().unwrap();
    assert_eq!(plan.sets.apply, { let mut v = vec![a1.clone(), a2.clone()]; v.sort(); v });
    assert_eq!(plan.sets.keep, vec![user.clone()]);
    assert!(plan.sets.undo.is_empty());
    assert!(!in_effect(&sbx, &s, a1), "nothing changes before yes");
    s.confirm_profile_switch();
    settle(&mut s);
    assert!(s.show_batch_report, "the result dialog opens");
    let batch_a = s.last_batch_report.as_ref().unwrap().batch_id.clone();
    assert!(in_effect(&sbx, &s, a1) && in_effect(&sbx, &s, a2));
    assert_eq!(s.profiles.store.active.as_deref(), Some(a.as_str()));
    assert_eq!(s.profiles.store.owned.keys().cloned().collect::<Vec<_>>(), plan.sets.apply);
    assert_eq!(s.profiles.store.switch_of_batch(&batch_a).unwrap().to, a, "history batch → switch");

    // B: A's two tweaks are undone, B's applied, the user's tweak stays.
    s.show_batch_report = false;
    assert!(s.request_profile_switch(&b));
    let plan = s.profiles.pending.clone().unwrap();
    assert_eq!(plan.sets.apply, vec![b1.clone()]);
    let undo: Vec<&String> = plan.sets.undo.iter().map(|(t, _)| t).collect();
    assert_eq!(undo.len(), 2);
    assert!(!undo.contains(&user));
    s.confirm_profile_switch();
    settle(&mut s);
    assert!(!in_effect(&sbx, &s, a1) && !in_effect(&sbx, &s, a2), "A's changes are undone");
    assert!(in_effect(&sbx, &s, b1));
    assert!(in_effect(&sbx, &s, user), "the user's own change stays");
    let done = s.profiles.last.as_ref().unwrap();
    assert_eq!(done.undo.undone.len(), 2, "{:?}", done.undo);
    assert!(done.undo.failed.is_empty());
    assert_eq!(s.profiles.store.owned.keys().cloned().collect::<Vec<_>>(), vec![b1.clone()]);

    // The ledger agrees: the user's row is still in effect, A's rows are undone.
    let ledger = StateLedger::new(&s.ledger_path).unwrap();
    for e in ledger.get_history().unwrap() {
        if &e.tweak_id == user {
            assert!(!e.rolled_back, "user's change undone");
        }
        if &e.tweak_id == a1 || &e.tweak_id == a2 {
            assert!(e.rolled_back);
        }
    }
    // The record survives a restart.
    let back = ProfilesPage::load(&s.profile_path).store;
    assert_eq!(back.active.as_deref(), Some(b.as_str()));
    assert_eq!(back.switches.len(), 2);
}

#[test]
fn the_user_undoing_a_profile_tweak_first_is_not_an_error() {
    let sbx = new_sandbox();
    let mut s = scanned(&sbx, false);
    let ids = simple_tweaks(&s, 2);
    let a = add(&mut s, "A", &ids);
    let b = add(&mut s, "B", &[]);
    assert!(s.request_profile_switch(&a));
    s.confirm_profile_switch();
    settle(&mut s);
    // The user undoes one of A's tweaks from the history.
    let ledger = StateLedger::new(&s.ledger_path).unwrap();
    winblast0::executor::engine::undo_tweaks_by_id_with(&ids[..1], &ledger, &*sbx).unwrap();
    s.force_scan();
    settle(&mut s);
    assert!(s.request_profile_switch(&b));
    s.confirm_profile_switch();
    settle(&mut s);
    let done = s.profiles.last.as_ref().unwrap();
    assert_eq!(done.undo.gone, vec![ids[0].clone()]);
    assert_eq!(done.undo.undone, vec![ids[1].clone()]);
    assert!(s.profiles.store.owned.is_empty());
}

#[test]
fn retired_ids_are_skipped_and_reported() {
    let sbx = new_sandbox();
    let mut s = scanned(&sbx, false);
    let ids = simple_tweaks(&s, 1);
    let old = add(&mut s, "Old", &["retired_tweak_that_no_longer_exists".to_string(), ids[0].clone()]);
    let plan = s.plan_profile_switch(&old).unwrap();
    assert_eq!(plan.skipped_unknown, vec!["retired_tweak_that_no_longer_exists".to_string()]);
    assert_eq!(plan.sets.apply, ids);
    assert!(s.request_profile_switch(&old));
    s.confirm_profile_switch();
    settle(&mut s);
    assert!(s.profiles.last.as_ref().unwrap().error.is_none());
    assert!(in_effect(&sbx, &s, &ids[0]));
}

#[test]
fn expert_tweaks_are_never_stored_or_applied() {
    let sbx = new_sandbox();
    let mut s = scanned(&sbx, false);
    let ids = simple_tweaks(&s, 1);
    let expert = s.tweaks.iter().find(|t| t.is_expert()).expect("an Expert tweak").id.clone();

    s.selected_tweaks.insert(expert.clone());
    s.selected_tweaks.insert(ids[0].clone());
    s.profiles.name_input = "Mixed".into();
    let id = s.save_selection_as_profile().unwrap();
    assert_eq!(s.profiles.store.get(&id).unwrap().tweak_ids, ids, "the Expert tweak was left out");
    assert!(s.profiles.note.contains('1'), "and the note says so: {}", s.profiles.note);

    // Only an Expert tweak: nothing to save.
    s.selected_tweaks.clear();
    s.selected_tweaks.insert(expert.clone());
    s.profiles.name_input = "Expert only".into();
    assert!(s.save_selection_as_profile().is_none());

    // A hand-edited file with an Expert id: refused when switching.
    let edited = add(&mut s, "Edited", std::slice::from_ref(&expert));
    let plan = s.plan_profile_switch(&edited).unwrap();
    assert_eq!(plan.refused, vec![expert]);
    assert!(plan.sets.apply.is_empty());
}

#[test]
fn a_laptop_skips_tweaks_that_add_heat() {
    let sbx = new_sandbox();
    let mut s = scanned(&sbx, true);
    let hot = s
        .tweaks
        .iter()
        .find(|t| {
            !t.is_expert()
                && t.easy_mode_included
                && fits_a_profile(t)
                && impact(&t.id).heat > 0
                && s.get_tweak_scan(&t.id).is_some_and(|r| r.current_state == TweakState::NotOptimized)
        })
        .expect("a tweak that adds heat")
        .id
        .clone();
    let p = add(&mut s, "Hot", std::slice::from_ref(&hot));
    let plan = s.plan_profile_switch(&p).unwrap();
    assert_eq!(plan.skipped_laptop, vec![hot.clone()]);
    assert!(plan.sets.apply.is_empty());
    assert!(!s.request_profile_switch(&p), "nothing to apply: no confirmation needed");

    s.laptop_override = Some(false);
    let plan = s.plan_profile_switch(&p).unwrap();
    assert!(plan.skipped_laptop.is_empty());
    assert_eq!(plan.sets.apply, vec![hot]);

    // A starting profile follows the preset engine, laptop rule included.
    s.laptop_override = Some(true);
    let gaming = s.profiles.store.profiles.iter().find(|p| p.preset.is_some()).unwrap().id.clone();
    let plan = s.plan_profile_switch(&gaming).unwrap();
    let preset = s.preset_plan(s.profiles.store.get(&gaming).unwrap().preset.unwrap());
    assert_eq!(plan.skipped_laptop, preset.skipped_on_this_pc);
}

#[test]
fn a_mode_only_profile_switches_at_once() {
    let sbx = new_sandbox();
    let mut s = scanned(&sbx, false);
    let quiet = s.profiles.store.add("Quiet".into(), Vec::new(), None, Some(ModeChoice::Mode(ThermalMode::Cool).key()));
    assert!(!s.request_profile_switch(&quiet), "no tweaks change: no window needed");
    assert!(s.profiles.pending.is_none());
    assert_eq!(s.profiles.store.active.as_deref(), Some(quiet.as_str()));
    assert!(!s.thermal_auto);
    assert!(s.tray_profiles().iter().any(|e| e.id == quiet && e.active));
    // The mode itself is set by its own worker.
    let start = Instant::now();
    while s.thermal_mode != ThermalMode::Cool {
        s.drain_worker_events();
        assert!(start.elapsed() < Duration::from_secs(30), "mode switched");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_profile_picked_before_the_first_scan_waits_for_it() {
    let sbx = new_sandbox();
    let ids = simple_tweaks(&scanned(&sbx, false), 1);
    let mut s = AppState::new_with_backend(sbx.clone());
    s.laptop_override = Some(false);
    let a = add(&mut s, "A", &ids);
    assert!(s.request_profile_switch(&a), "the window opens");
    assert!(s.profiles.pending.is_none(), "no plan before it is known what is in effect");
    settle(&mut s);
    assert_eq!(s.profiles.pending.as_ref().expect("the confirmation").sets.apply, ids);
    assert!(!in_effect(&sbx, &s, &ids[0]));
}

#[test]
fn cancel_changes_no_tweak() {
    let sbx = new_sandbox();
    let mut s = scanned(&sbx, false);
    let ids = simple_tweaks(&s, 1);
    let a = add(&mut s, "A", &ids);
    assert!(s.request_profile_switch(&a));
    s.cancel_profile_switch();
    assert!(s.profiles.pending.is_none());
    assert!(!in_effect(&sbx, &s, &ids[0]));
    assert_eq!(s.profiles.store.active, None);
}

#[test]
fn a_profiles_file_from_a_newer_version_is_left_alone() {
    let sbx = new_sandbox();
    let s = scanned(&sbx, false);
    let file = path_next_to(&s.profile_path);
    let newer = r#"{"version": 7, "profiles": [{"id": "x", "name": "Future"}]}"#;
    std::fs::write(&file, newer).unwrap();
    drop(s);
    let mut s = scanned(&sbx, false);
    assert!(s.profiles.load_error.is_some());
    s.profiles.name_input = "New".into();
    s.profiles.with_mode = true;
    assert!(s.save_selection_as_profile().is_none());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), newer, "not overwritten");
}
