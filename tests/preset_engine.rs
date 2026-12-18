//! 2.0 "one preset engine": presets, Auto-Tune and its plan list pick with one rule, and the rule
//! looks at this PC (a laptop leaves out tweaks that add heat).

use std::sync::Arc;

use winblast0::app::{AppState, PresetKind};
use winblast0::backend::SandboxEnv;
use winblast0::core::risk::load_embedded_rules;
use winblast0::core::tweak_explain::impact;
use winblast0::tools::automation::{create_auto_tune_plan_for, AutoTuneProfile, Machine};

#[test]
fn a_laptop_gets_the_desktop_list_minus_the_tweaks_that_add_heat() {
    let tweaks = load_embedded_rules();
    for &profile in AutoTuneProfile::all() {
        let desktop = create_auto_tune_plan_for(&tweaks, profile, Machine::DESKTOP);
        let laptop = create_auto_tune_plan_for(&tweaks, profile, Machine::LAPTOP);
        assert!(desktop.skipped_on_this_pc.is_empty());
        let mut both: Vec<_> = laptop.recommended_tweak_ids.iter().chain(&laptop.skipped_on_this_pc).cloned().collect();
        both.sort();
        let mut want = desktop.recommended_tweak_ids.clone();
        want.sort();
        assert_eq!(both, want, "{profile:?}: nothing else changes");
        let limit = if profile == AutoTuneProfile::GamingLowLatency { 1 } else { 0 };
        for id in &laptop.recommended_tweak_ids {
            assert!(impact(id).heat <= limit, "{profile:?} picks {id} on a laptop");
        }
        for id in &laptop.skipped_on_this_pc {
            assert!(impact(id).heat > limit);
        }
    }
}

#[test]
fn battery_saving_never_picks_a_tweak_that_adds_heat() {
    let tweaks = load_embedded_rules();
    for machine in [Machine::DESKTOP, Machine::LAPTOP] {
        let plan = create_auto_tune_plan_for(&tweaks, AutoTuneProfile::LaptopBatterySaving, machine);
        assert!(!plan.recommended_tweak_ids.is_empty());
        for id in &plan.recommended_tweak_ids {
            assert!(impact(id).heat <= 0, "{id}");
        }
    }
}

fn scanned(laptop: bool) -> AppState {
    let tweaks = load_embedded_rules();
    let sbx = SandboxEnv::new();
    sbx.seed_all_tweaks(&tweaks);
    let mut s = AppState::new_with_backend(Arc::new(sbx));
    s.laptop_override = Some(laptop);
    s.start_scan();
    let start = std::time::Instant::now();
    while s.is_scanning || s.scan_results.is_empty() {
        s.drain_worker_events();
        assert!(start.elapsed().as_secs() < 30, "scan");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    s
}

#[test]
fn the_preset_selects_exactly_the_list_the_plan_shows() {
    for laptop in [false, true] {
        let mut s = scanned(laptop);
        let plan = s.preset_plan(AutoTuneProfile::GamingLowLatency);
        s.apply_preset(PresetKind::Gaming);
        let mut picked: Vec<_> = s.selected_tweaks.iter().cloned().collect();
        picked.sort();
        let mut shown = plan.recommended_tweak_ids.clone();
        shown.sort();
        assert_eq!(picked, shown, "laptop={laptop}");
        for id in &picked {
            let t = s.tweaks.iter().find(|t| &t.id == id).unwrap();
            assert!(!t.is_expert());
        }
    }
}
