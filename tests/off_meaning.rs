//! 2.0 "one meaning for Off": Off puts back the value recorded before WinBlast changed it and
//! nothing else; "Reset to Windows defaults" is a separate, recorded (undoable) action.

use winblast0::backend::{SandboxEnv, SystemBackend};
use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::risk::{load_embedded_rules, TweakAction};
use winblast0::executor::engine::{
    apply_tweak_with, reset_to_windows_default_with, undo_tweak_with, undo_tweaks_by_id_with,
};

const ID: &str = "disable_taskbar_task_view";

fn value(sbx: &SandboxEnv) -> Option<(u32, String)> {
    let tweaks = load_embedded_rules();
    let t = tweaks.iter().find(|t| t.id == ID).unwrap();
    let TweakAction::RegistryDword { hive, path, name, .. } = &t.actions[0] else { panic!() };
    sbx.reg_get_raw(hive, path, name).map(|r| (r.reg_type, r.hex_bytes))
}

#[test]
fn off_restores_the_recorded_value_and_reports_tweaks_without_one() {
    let tweaks = load_embedded_rules();
    let t = tweaks.iter().find(|t| t.id == ID).unwrap();
    let sbx = SandboxEnv::new();
    sbx.seed_all_tweaks(&tweaks);
    let ledger = StateLedger::in_memory().unwrap();
    let before = value(&sbx);

    apply_tweak_with(t, &ledger, &sbx).unwrap();
    let applied = value(&sbx);
    assert_ne!(applied, before);
    let other = "menu_show_delay".to_string();
    let (n, unrecorded) = undo_tweaks_by_id_with(&[ID.to_string(), other.clone()], &ledger, &sbx).unwrap();
    assert!(n > 0);
    assert_eq!(unrecorded, [other], "a tweak WinBlast never changed is named, not reset");
    assert_eq!(value(&sbx), before, "Off put back exactly what was there");

    // Applied outside WinBlast (no history): Off changes nothing.
    let ledger2 = StateLedger::in_memory().unwrap();
    apply_tweak_with(t, &StateLedger::in_memory().unwrap(), &sbx).unwrap();
    let outside = value(&sbx);
    let (n, unrecorded) = undo_tweaks_by_id_with(&[ID.to_string()], &ledger2, &sbx).unwrap();
    assert_eq!((n, unrecorded), (0, vec![ID.to_string()]));
    assert_eq!(value(&sbx), outside);
}

#[test]
fn reset_to_windows_default_is_separate_and_can_be_undone() {
    let tweaks = load_embedded_rules();
    let t = tweaks.iter().find(|t| t.id == ID).unwrap();
    let sbx = SandboxEnv::new();
    sbx.seed_all_tweaks(&tweaks);
    let ledger = StateLedger::in_memory().unwrap();
    apply_tweak_with(t, &StateLedger::in_memory().unwrap(), &sbx).unwrap();
    let applied = value(&sbx);

    reset_to_windows_default_with(&[ID.to_string()], &tweaks, &ledger, &sbx).unwrap();
    let TweakAction::RegistryDword { default_value, .. } = &t.actions[0] else { panic!() };
    assert_eq!(value(&sbx).map(|v| v.1), Some(hex::encode_le(*default_value)), "Windows default set");
    assert!(undo_tweak_with(ID, &ledger, &sbx).unwrap().is_some(), "the reset is in the history");
    assert_eq!(value(&sbx), applied, "undoing the reset restores the value before it");
}

mod hex {
    pub fn encode_le(v: u32) -> String {
        v.to_le_bytes().iter().map(|b| format!("{b:02x}")).collect()
    }
}
