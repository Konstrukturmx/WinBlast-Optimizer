//! A batch goes on after a failing tweak, reads every applied tweak back, and groups its ledger
//! rows under one batch id (2.0 M1). Sandbox only.

use winblast0::backend::SandboxEnv;
use winblast0::backup::state_ledger::{Readback, StateLedger};
use winblast0::core::risk::load_embedded_rules;
use winblast0::executor::engine::{apply_batch_with, TweakOutcome};

const IDS: [&str; 3] = ["menu_show_delay", "disable_taskbar_task_view", "disable_taskbar_people_button"];

#[test]
fn one_failure_does_not_stop_the_batch_and_applied_tweaks_are_read_back() {
    let tweaks = load_embedded_rules();
    for id in IDS {
        assert!(tweaks.iter().any(|t| t.id == id), "{id} is in the catalog");
    }
    let sbx = SandboxEnv::new();
    sbx.seed_all_tweaks(&tweaks);
    let ledger = StateLedger::in_memory().unwrap();
    // The People button tweak is for Windows 10 only; the sandbox reports Windows 11, so it fails.
    let ids: Vec<String> = IDS.iter().map(|s| s.to_string()).collect();
    let report = apply_batch_with(&ids, &tweaks, &ledger, &sbx);

    assert_eq!(report.results.len(), 3, "{report:?}");
    let failed = report.failed();
    assert_eq!(failed.len(), 1, "{report:?}");
    assert_eq!(failed[0].0, "disable_taskbar_people_button");
    assert!(!failed[0].1.is_empty(), "the reason is kept: {failed:?}");
    assert_eq!(report.applied(), 2, "the other two still ran: {report:?}");
    assert!(report.unverified().is_empty(), "both read back as applied: {report:?}");

    // Ledger: rows only for the applied tweaks, all in this batch, each read back as matching.
    let rows = ledger.batch_entries(&report.batch_id).unwrap();
    assert!(!rows.is_empty());
    for id in &rows {
        let entry = ledger.get_entry(*id).unwrap().unwrap();
        assert_ne!(entry.tweak_id, failed[0].0, "the failed tweak left no row");
        let meta = ledger.entry_meta(*id).unwrap().unwrap();
        assert_eq!(meta.readback, Some(Readback::Matches), "{}", entry.tweak_id);
        assert!(meta.catalog_version.is_some());
    }
    assert_eq!(ledger.get_history().unwrap().len(), rows.len(), "nothing outside the batch");
}

#[test]
fn already_applied_tweaks_are_reported_unchanged_and_unknown_ids_as_failed() {
    let tweaks = load_embedded_rules();
    let sbx = SandboxEnv::new();
    sbx.seed_all_tweaks(&tweaks);
    let ledger = StateLedger::in_memory().unwrap();
    let first = apply_batch_with(&[IDS[0].to_string()], &tweaks, &ledger, &sbx);
    assert!(matches!(first.results[0].1, TweakOutcome::Applied { verified: true, .. }), "{first:?}");
    let again = apply_batch_with(&[IDS[0].to_string(), "no_such_tweak".to_string()], &tweaks, &ledger, &sbx);
    let by_id = |id: &str| again.results.iter().find(|(i, _)| i == id).map(|(_, o)| o.clone());
    assert!(
        matches!(by_id(IDS[0]), Some(TweakOutcome::Unchanged | TweakOutcome::Applied { verified: true, .. })),
        "{again:?}"
    );
    assert_eq!(by_id("no_such_tweak"), Some(TweakOutcome::Failed("not in the catalog".into())));
    assert_ne!(first.batch_id, again.batch_id);
}
