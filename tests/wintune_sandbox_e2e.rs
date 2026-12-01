//! Windows settings engine (`wintune`): every change is applied, read back and undone in the
//! sandbox. Nothing here touches the real system.

use proptest::prelude::*;
use std::collections::BTreeMap;

use winblast0::backup::preset_sharing::{
    PresetCategory, PresetGuards, PresetMetadata, PresetPackage, SignaturePolicy,
};
use winblast0::backup::profile_io::{
    export_profile_with_settings, import_profile, import_profile_with_settings,
};
use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::backend::{SandboxEnv, SystemBackend};
use winblast0::core::reg_helpers::RegRawSnapshot;
use winblast0::core::risk::{
    OsRequirement, Reversibility, RiskLevel, RiskValuation, TweakAction, TweakDefinition,
};
use winblast0::core::wintune_catalog::{
    catalog, ledger_title, parse_catalog, split_known, Kind, SettingDefinition, SettingValue,
    SettingValues, EMBEDDED,
};
use winblast0::executor::engine::{
    apply_tweak_with, rollback_entry_with, undo_or_reset_tweaks_by_id_with, undo_tweak_with,
};
use winblast0::executor::wintune_engine::{
    apply_imported, apply_setting, undo_setting, unattend_tweaks,
};
use winblast0::scanner::wintune_scanner::{scan_setting, Blocked, NotApplicable, SettingState};
use winblast0::scanner::{scan_single_tweak_with, TweakState};
use winblast0::tools::autounattend::{generate_autounattend_xml, UnattendOptions};

const KEY: &str = r"Software\WinBlast0Test\Tune";
const DISPLAY_SUB: &str = "7516b95f-f776-4464-8c53-06167f40cc99";
const DISPLAY_SET: &str = "3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e";
const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

fn head(id: &str, extra: &str) -> String {
    format!(
        "[[settings]]\nid = \"{id}\"\ntitle = \"T {id}\"\ntext = \"x\"\npage = \"privacy\"\ngroup = \"g\"\nkind = \"choice\"\n{extra}\n"
    )
}

fn option(id: &str, ops: &[&str]) -> String {
    let mut s = format!("[[settings.options]]\nid = \"{id}\"\ntitle = \"{id}\"\n");
    for op in ops {
        s += &format!("[[settings.options.ops]]\n{op}\n");
    }
    s
}

fn dword(name: &str, v: u32, flags: &str) -> String {
    format!("type = \"dword\"\nkey = 'HKCU\\{KEY}'\nname = \"{name}\"\nvalue = {v}\n{flags}")
}

fn one(toml: &str) -> SettingDefinition {
    parse_catalog(&[toml]).expect("valid catalog").remove(0)
}

fn opt(id: &str) -> SettingValue {
    SettingValue::Option(id.to_string())
}

fn ledger() -> StateLedger {
    StateLedger::in_memory().unwrap()
}

/// Rows that could still be undone, as the next start of the app would see them: unconfirmed
/// rows become undo entries there.
fn open_rows(l: &StateLedger) -> usize {
    l.reconcile_pending().unwrap();
    l.get_history().unwrap().iter().filter(|e| !e.rolled_back).count()
}

/// Everything a setting can change, in a comparable form.
fn snapshot(s: &SandboxEnv) -> BTreeMap<String, String> {
    let st = s.state_read();
    let mut m = BTreeMap::new();
    for (k, v) in &st.registry {
        m.insert(format!("d {k:?}"), format!("{v}"));
    }
    for (k, v) in &st.reg_strings {
        m.insert(format!("s {k:?}"), format!("{v:?}"));
    }
    for (k, v) in &st.reg_binaries {
        m.insert(format!("b {k:?}"), format!("{v:?}"));
    }
    for (k, v) in &st.reg_raw {
        m.insert(format!("r {k:?}"), format!("{v:?}"));
    }
    for (k, v) in &st.services {
        m.insert(format!("svc {k}"), format!("{v}"));
    }
    for (k, v) in &st.tasks {
        m.insert(format!("task {k:?}"), format!("{v:?}"));
    }
    for (k, v) in &st.power_settings {
        m.insert(format!("p {k:?}"), format!("{v:?}"));
    }
    m
}

fn all_kinds() -> SettingDefinition {
    let text = |v: &str| {
        format!("type = \"text\"\nkey = 'HKCU\\{KEY}'\nname = \"Txt\"\nvalue = \"{v}\"")
    };
    let entry = |v: u8| {
        format!("type = \"entry\"\nkey = 'HKCU\\{KEY}'\nname = \"Pairs\"\nentry = \"Auto\"\nvalue = \"{v}\"")
    };
    let bit = |v: u8| {
        format!("type = \"bit\"\nkey = 'HKCU\\{KEY}'\nname = \"Mask\"\nbyte = 1\nmin_length = 2\nmask = 4\nbits = {v}\ntemplate = \"0000\"")
    };
    let svc = |v: u32| format!("type = \"service\"\nservice = \"DiagTrack\"\nstart = {v}");
    let task = |v: bool| format!("type = \"task\"\ntask = '\\Test\\Task'\nenabled = {v}");
    let abs = format!("type = \"absent\"\nkey = 'HKCU\\{KEY}'\nname = \"Gone\"");
    one(&(head("kinds", "")
        + &option("a", &[&dword("Num", 1, ""), &text("a"), &entry(1), &bit(4), &svc(4), &task(false), &abs])
        + &option("b", &[&dword("Num", 2, ""), &text("b"), &entry(0), &bit(0), &svc(3), &task(true), &dword("Gone", 9, "")])
        + &option("c", &[&dword("Num", 3, ""), &text("c"), &entry(2), &bit(0), &svc(2), &task(true), &dword("Gone", 8, "")])))
}

/// A PC with every service of the catalog and one monitor.
fn full_sandbox() -> SandboxEnv {
    let s = SandboxEnv::new();
    {
        let mut st = s.state_write();
        for name in catalog().iter().flat_map(|d| d.services()) {
            st.services.insert(name.to_lowercase(), 3);
        }
        st.monitor_stores = vec!["SAM79ABHNAL1_00".into()];
        st.connected_monitors = vec!["SAM79AB".into()];
    }
    s
}

fn kinds_sandbox() -> SandboxEnv {
    let s = SandboxEnv::new();
    s.state_write().tasks.insert(r"\test\task".to_string(), true);
    s
}

fn simple(id: &str) -> SettingDefinition {
    one(&(head(id, "default = \"off\"")
        + &option("on", &[&dword("V", 1, "")])
        + &option("off", &[&dword("V", 0, "flags = { absent_ok = true }")])))
}

fn tweak(id: &str, name: &str, v: u32) -> TweakDefinition {
    TweakDefinition {
        id: id.into(),
        title: id.into(),
        category: "t".into(),
        description: "t".into(),
        easy_mode_included: false,
        os_req: OsRequirement { min_build: 0, max_build: None, editions: vec![] },
        valuation: RiskValuation {
            stability_risk: RiskLevel::Safe,
            performance_gain: 0,
            privacy_gain: 0,
            reversibility: Reversibility::Instant,
            broken_features: vec![],
        },
        actions: vec![TweakAction::RegistryDword {
            hive: "HKCU".into(),
            path: KEY.into(),
            name: name.into(),
            optimized_value: v,
            default_value: 0,
            only_if_key_exists: false,
        }],
        gpu_vendor: None,
        sub_category: None,
        unattend_safe: false,
        source_attribution: None,
        fallbacks: vec![],
        prerequisites: vec![],
        conflicts_with: vec![],
    }
}

// ── Catalog ─────────────────────────────────────────────────────────────────

#[test]
fn embedded_catalog_is_valid() {
    let c = parse_catalog(EMBEDDED).expect("embedded settings catalog");
    assert!(!c.is_empty());
    assert_eq!(catalog().len(), c.len());
    for s in &c {
        assert_eq!(ledger_title(&s.ledger_id()), Some(s.title.as_str()));
    }
    // A setting a newer catalog dropped keeps its id; other owners are not settings.
    assert_eq!(ledger_title("setting:retired"), Some("retired"));
    assert_eq!(ledger_title("disable_diagtrack"), None);
}

#[test]
fn invalid_catalogs_are_rejected() {
    let on = option("on", &[&dword("V", 1, "")]);
    let off = option("off", &[&dword("V", 0, "")]);
    let bad: Vec<(&str, String)> = vec![
        ("one option", head("x", "") + &on),
        ("duplicate setting", head("x", "") + &on + &off + &head("x", "") + &on + &off),
        ("duplicate option", head("x", "") + &on + &on),
        ("unknown default", head("x", "default = \"nope\"") + &on + &off),
        ("unknown recommended", head("x", "recommended = \"nope\"") + &on + &off),
        ("risk without warning", head("x", "risk = \"security\"") + &on + &off),
        ("unknown field", head("x", "recomended = \"on\"") + &on + &off),
        ("bad id", head("Bad:Id", "") + &on + &off),
        ("empty option", head("x", "") + &on + &option("off", &[])),
        ("empty build range", head("x", "requires = { builds = [{ min = 5, max = 4 }] }") + &on + &off),
        ("write-only", head("x", "") + &on + &option("off", &[&dword("V", 0, "flags = { write_only = true }")])),
        ("both match absent", head("x", "")
            + &option("on", &[&dword("V", 1, "flags = { absent_ok = true }")])
            + &option("off", &[&dword("V", 0, "flags = { absent_ok = true }")])),
        ("subset of another option", head("x", "")
            + &on
            + &option("more", &[&dword("V", 1, ""), &dword("W", 1, "")])),
        ("told apart only by a conditional value", head("x", "")
            + &option("on", &[&dword("V", 1, ""), &dword("C", 1, "flags = { only_if_key_exists = true }")])
            + &option("off", &[&dword("V", 1, ""), &dword("C", 0, "flags = { only_if_key_exists = true }")])),
        ("same value twice", head("x", "") + &off + &option("on", &[&dword("V", 1, ""), &dword("v", 2, "")])),
        ("HKCR", head("x", "") + &off + &option("on", &["type = \"dword\"\nkey = 'HKCR\\a\\b'\nname = \"V\"\nvalue = 1"])),
        ("parent path", head("x", "") + &off + &option("on", &["type = \"dword\"\nkey = 'HKLM\\a\\..\\b'\nname = \"V\"\nvalue = 1"])),
        ("protected service", head("x", "")
            + &option("on", &["type = \"service\"\nservice = \"RpcSs\"\nstart = 2"])
            + &option("off", &["type = \"service\"\nservice = \"RpcSs\"\nstart = 4"])),
        ("power without GUIDs", head("x", "").replace("choice", "power")),
    ];
    for (what, toml) in bad {
        assert!(parse_catalog(&[&toml]).is_err(), "accepted: {what}");
    }
    assert!(parse_catalog(&[&(head("x", "") + &on + &off)]).is_ok());
}

// ── Round trips ─────────────────────────────────────────────────────────────

#[test]
fn every_embedded_option_round_trips() {
    for def in catalog().iter().filter(|d| !d.read_only) {
        let s = full_sandbox();
        if let Some(p) = &def.power {
            s.write_power_setting_index(None, &p.subgroup, &p.setting, Some(600), Some(300), false)
                .unwrap();
        }
        let before = snapshot(&s);
        let values: Vec<SettingValue> = match def.kind {
            Kind::Choice => def.options.iter().map(|o| opt(&o.id)).collect(),
            Kind::Power => vec![SettingValue::Power { ac: Some(120), dc: Some(60) }],
        };
        for v in values {
            let l = ledger();
            let changed = apply_setting(def, &v, &l, &s).unwrap_or_else(|e| panic!("{}: {e}", def.id));
            match (&v, scan_setting(def, &s).state) {
                (SettingValue::Option(id), SettingState::Option(now)) => assert_eq!(*id, now),
                (SettingValue::Power { ac, dc }, SettingState::Power { ac: a, dc: d }) => {
                    assert_eq!((*ac, *dc), (a, d));
                }
                other => panic!("{}: {other:?}", def.id),
            }
            assert_eq!(open_rows(&l) > 0, changed > 0);
            undo_setting(def, &l, &s).unwrap();
            assert_eq!(snapshot(&s), before, "{} not restored", def.id);
            assert_eq!(open_rows(&l), 0);
        }
    }
}

#[test]
fn all_operation_kinds_round_trip_byte_exact() {
    let def = all_kinds();
    for pre in 0..3 {
        let s = kinds_sandbox();
        match pre {
            // Values missing altogether.
            0 => {}
            // Plain values the user set.
            1 => {
                s.reg_set_dword("HKCU", KEY, "Num", 77).unwrap();
                s.reg_set_dword("HKCU", KEY, "Gone", 5).unwrap();
                s.reg_set_string("HKCU", KEY, "Txt", "mine", false, None).unwrap();
                s.reg_set_string("HKCU", KEY, "Pairs", "Other=7;Auto=9;", false, None).unwrap();
                s.reg_set_binary("HKCU", KEY, "Mask", &[0xff, 0xf0, 0x0f]).unwrap();
            }
            // Foreign types.
            _ => {
                let q = RegRawSnapshot { reg_type: 11, hex_bytes: "0102030405060708".into() };
                for n in ["Num", "Gone", "Txt"] {
                    s.reg_set_raw("HKCU", KEY, n, &q).unwrap();
                }
            }
        }
        let before = snapshot(&s);
        for id in ["a", "b", "c"] {
            let l = ledger();
            apply_setting(&def, &opt(id), &l, &s).unwrap();
            assert_eq!(scan_setting(&def, &s).state, SettingState::Option(id.into()));
            // Applying again changes nothing.
            assert_eq!(apply_setting(&def, &opt(id), &l, &s).unwrap(), 0);
            undo_setting(&def, &l, &s).unwrap();
            assert_eq!(snapshot(&s), before, "start state {pre}, option {id}");
            assert_eq!(undo_setting(&def, &l, &s).unwrap(), None);
        }
    }
}

#[test]
fn other_entries_and_bits_are_left_alone() {
    let def = all_kinds();
    let s = kinds_sandbox();
    s.reg_set_string("HKCU", KEY, "Pairs", "Other=7;Auto=9;", false, None).unwrap();
    s.reg_set_binary("HKCU", KEY, "Mask", &[0xff, 0xf0, 0x0f]).unwrap();
    apply_setting(&def, &opt("a"), &ledger(), &s).unwrap();
    assert_eq!(s.reg_get_string("HKCU", KEY, "Pairs", None).unwrap().value, "Other=7;Auto=1;");
    assert_eq!(s.reg_get_binary("HKCU", KEY, "Mask").unwrap(), vec![0xff, 0xf4, 0x0f]);
}

#[test]
fn editing_part_of_a_foreign_value_is_refused() {
    let def = all_kinds();
    let s = kinds_sandbox();
    s.reg_set_dword("HKCU", KEY, "Pairs", 1).unwrap();
    let before = snapshot(&s);
    let l = ledger();
    assert!(apply_setting(&def, &opt("a"), &l, &s).is_err());
    assert_eq!(snapshot(&s), before);
    assert_eq!(l.get_history().unwrap().len(), 0);
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: std::env::var("PROPTEST_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(60),
        ..ProptestConfig::default()
    })]

    /// Any sequence of choices, then one undo, is the state before the first choice.
    #[test]
    fn any_sequence_then_undo_restores(
        picks in prop::collection::vec(0usize..3, 1..8),
        num in prop::option::of(any::<u32>()),
        txt in prop::option::of("[a-z]{0,6}"),
    ) {
        let def = all_kinds();
        let s = kinds_sandbox();
        if let Some(n) = num { s.reg_set_dword("HKCU", KEY, "Num", n).unwrap(); }
        if let Some(t) = &txt { s.reg_set_string("HKCU", KEY, "Txt", t, false, None).unwrap(); }
        let before = snapshot(&s);
        let l = ledger();
        for p in picks {
            let id = ["a", "b", "c"][p];
            apply_setting(&def, &opt(id), &l, &s).unwrap();
            prop_assert_eq!(scan_setting(&def, &s).state, SettingState::Option(id.into()));
        }
        undo_setting(&def, &l, &s).unwrap();
        prop_assert_eq!(snapshot(&s), before);
        prop_assert_eq!(open_rows(&l), 0);
    }
}

// ── Reading ─────────────────────────────────────────────────────────────────

#[test]
fn unknown_values_are_custom_and_missing_is_the_default() {
    let def = simple("x");
    let s = SandboxEnv::new();
    assert_eq!(scan_setting(&def, &s).state, SettingState::Option("off".into()));
    s.reg_set_dword("HKCU", KEY, "V", 5).unwrap();
    assert_eq!(scan_setting(&def, &s).state, SettingState::Custom);
    s.reg_set_string("HKCU", KEY, "V", "hello", false, None).unwrap();
    assert_eq!(scan_setting(&def, &s).state, SettingState::Custom);
}

#[test]
fn resetting_leaves_a_missing_value_missing() {
    let def = one(&(head("x", "")
        + &option("on", &[&dword("V", 1, "")])
        + &option("unset", &[&format!("type = \"absent\"\nkey = 'HKCU\\{KEY}'\nname = \"V\"")])));
    let s = SandboxEnv::new();
    let l = ledger();
    assert_eq!(apply_setting(&def, &opt("unset"), &l, &s).unwrap(), 0);
    assert!(!s.reg_key_exists("HKCU", KEY), "no key may be created");
    assert_eq!(l.get_history().unwrap().len(), 0);
}

#[test]
fn exclusive_options_remove_each_others_values() {
    let def = one(&(head("x", "exclusive = true\ndefault = \"normal\"")
        + &option("normal", &[&format!("type = \"absent\"\nkey = 'HKCU\\{KEY}'\nname = \"A\"")])
        + &option("notify", &[&dword("A", 2, "")])
        + &option("pause", &[&dword("A", 1, ""), &dword("B", 1, "")])));
    let s = SandboxEnv::new();
    let l = ledger();
    for id in ["pause", "notify", "pause", "normal"] {
        apply_setting(&def, &opt(id), &l, &s).unwrap();
        assert_eq!(scan_setting(&def, &s).state, SettingState::Option(id.into()));
        assert_eq!(s.reg_get_dword("HKCU", KEY, "B").is_some(), id == "pause");
    }
    undo_setting(&def, &l, &s).unwrap();
    assert_eq!(scan_setting(&def, &s).state, SettingState::Option("normal".into()));
}

#[test]
fn conditional_keys_are_never_created() {
    let cond = r"Software\WinBlast0Test\Cond";
    let c = |v: u32| {
        format!("type = \"dword\"\nkey = 'HKCU\\{cond}'\nname = \"C\"\nvalue = {v}\nflags = {{ only_if_key_exists = true }}")
    };
    let def = one(&(head("x", "")
        + &option("on", &[&dword("V", 1, ""), &c(1)])
        + &option("off", &[&dword("V", 0, ""), &c(0)])));
    let s = SandboxEnv::new();
    apply_setting(&def, &opt("off"), &ledger(), &s).unwrap();
    assert!(!s.reg_key_exists("HKCU", cond));
    assert_eq!(scan_setting(&def, &s).state, SettingState::Option("off".into()));
    // Once the key exists it counts.
    s.reg_set_dword("HKCU", cond, "C", 1).unwrap();
    assert_eq!(scan_setting(&def, &s).state, SettingState::Custom);
    apply_setting(&def, &opt("off"), &ledger(), &s).unwrap();
    assert_eq!(s.reg_get_dword("HKCU", cond, "C"), Some(0));

    // A setting made only of conditional operations is not available without the key.
    let only = one(&(head("y", "") + &option("on", &[&c(1)]) + &option("off", &[&c(0)])));
    let s = SandboxEnv::new();
    assert_eq!(scan_setting(&only, &s).state, SettingState::NotApplicable(NotApplicable::Missing));
    assert!(apply_setting(&only, &opt("on"), &ledger(), &s).is_err());
}

#[test]
fn conditional_tweak_action_is_skipped_without_its_key() {
    let cond = r"Software\WinBlast0Test\Cond";
    let mut t = tweak("cond_tweak", "V", 1);
    t.actions.push(TweakAction::RegistryDword {
        hive: "HKCU".into(),
        path: cond.into(),
        name: "C".into(),
        optimized_value: 1,
        default_value: 0,
        only_if_key_exists: true,
    });
    let s = SandboxEnv::new();
    let l = ledger();
    assert_eq!(apply_tweak_with(&t, &l, &s).unwrap(), 1);
    assert!(!s.reg_key_exists("HKCU", cond));
    assert_eq!(scan_single_tweak_with(&s, &t, 26100, "Pro").current_state, TweakState::AlreadyOptimized);
    s.reg_set_dword("HKCU", cond, "C", 0).unwrap();
    assert_eq!(scan_single_tweak_with(&s, &t, 26100, "Pro").current_state, TweakState::PartiallyOptimized);
    assert_eq!(apply_tweak_with(&t, &l, &s).unwrap(), 1);
    undo_tweak_with(&t.id, &l, &s).unwrap();
    assert_eq!(s.reg_get_dword("HKCU", cond, "C"), Some(0));
}

#[test]
fn missing_service_or_task_is_not_available() {
    let svc = |v: u32| format!("type = \"service\"\nservice = \"NoSuchSvc\"\nstart = {v}");
    let def = one(&(head("x", "") + &option("off", &[&svc(4)]) + &option("manual", &[&svc(3)])));
    let s = SandboxEnv::new();
    assert_eq!(scan_setting(&def, &s).state, SettingState::NotApplicable(NotApplicable::Missing));
    assert!(apply_setting(&def, &opt("off"), &ledger(), &s).is_err());
}

#[test]
fn build_battery_and_lid_gates() {
    let s = SandboxEnv::new();
    let build = s.detect_os().unwrap().build_number;
    let gated = |extra: &str| {
        one(&(head("x", extra)
            + &option("on", &[&dword("V", 1, "")])
            + &option("off", &[&dword("V", 0, "flags = { absent_ok = true }")])))
    };
    let state = |d: &SettingDefinition| scan_setting(d, &s).state;
    let inside = gated(&format!(
        "requires = {{ builds = [{{ min = 1, max = 2 }}, {{ min = {build}, max = {build} }}] }}"
    ));
    assert_eq!(state(&inside), SettingState::Option("off".into()));
    // A gap between two ranges is outside.
    let gap = gated(&format!(
        "requires = {{ builds = [{{ min = 1, max = {} }}, {{ min = {} }}] }}",
        build - 1,
        build + 1
    ));
    assert_eq!(state(&gap), SettingState::NotApplicable(NotApplicable::Build));
    let lid = gated("requires = { lid = true }");
    let bat = gated("requires = { battery = true }");
    assert_eq!(state(&lid), SettingState::Option("off".into()));
    s.state_write().power_caps =
        Some(winblast0::hardware::power::PowerCapabilities::default());
    assert_eq!(state(&lid), SettingState::NotApplicable(NotApplicable::NoLid));
    assert_eq!(state(&bat), SettingState::NotApplicable(NotApplicable::NoBattery));
    // Unknown hardware is reported as unknown, not as absent.
    s.state_write().power_caps = None;
    assert!(matches!(state(&bat), SettingState::Unreadable(_)));
    assert!(apply_setting(&bat, &opt("on"), &ledger(), &s).is_err());
}

#[test]
fn policy_and_other_user_block_changes() {
    let pol = r"Software\Policies\WinBlast0Test";
    let def = one(&(head("x", &format!("policies = [{{ key = 'HKLM\\{pol}', name = \"P\" }}]"))
        + &option("on", &[&dword("V", 1, "")])
        + &option("off", &[&dword("V", 0, "flags = { absent_ok = true }")])));
    let s = SandboxEnv::new();
    let l = ledger();
    assert_eq!(scan_setting(&def, &s).blocked, None);
    s.reg_set_dword("HKLM", pol, "P", 1).unwrap();
    assert!(matches!(scan_setting(&def, &s).blocked, Some(Blocked::ManagedByPolicy(p)) if p.ends_with("\\P")));
    assert!(apply_setting(&def, &opt("on"), &l, &s).is_err());
    s.reg_delete_value("HKLM", pol, "P").unwrap();

    apply_setting(&def, &opt("on"), &l, &s).unwrap();
    s.state_write().session_user = Some(false);
    assert_eq!(scan_setting(&def, &s).blocked, Some(Blocked::OtherUser));
    assert!(apply_setting(&def, &opt("off"), &l, &s).is_err());
    assert!(undo_setting(&def, &l, &s).is_err());
    assert_eq!(s.reg_get_dword("HKCU", KEY, "V"), Some(1));
    // Unknown is not treated as "another user".
    s.state_write().session_user = None;
    undo_setting(&def, &l, &s).unwrap();
}

#[test]
fn monitor_settings_touch_only_connected_monitors() {
    let base = r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers\MonitorDataStore";
    let op = |v: u32, f: &str| {
        format!("type = \"dword\"\nkey = 'HKLM\\{base}\\<MONITOR_DATA_STORE>'\nname = \"Acm\"\nvalue = {v}\n{f}")
    };
    let def = one(&(head("x", "")
        + &option("on", &[&op(1, "")])
        + &option("off", &[&op(0, "flags = { absent_ok = true }")])));
    let s = SandboxEnv::new();
    assert_eq!(scan_setting(&def, &s).state, SettingState::NotApplicable(NotApplicable::Missing));
    {
        let mut st = s.state_write();
        st.monitor_stores = ["SAM79ABHNAL1_00", "DELA0B1X_01", "NOEDID"].map(String::from).to_vec();
        st.connected_monitors = ["sam79ab", "DELA0B1", "GSM0001"].map(String::from).to_vec();
    }
    let at = |m: &str| s.reg_get_dword("HKLM", &format!("{base}\\{m}"), "Acm");
    let l = ledger();
    assert_eq!(apply_setting(&def, &opt("on"), &l, &s).unwrap(), 2);
    assert_eq!(open_rows(&l), 2, "one ledger row per monitor");
    assert_eq!((at("SAM79ABHNAL1_00"), at("DELA0B1X_01"), at("NOEDID")), (Some(1), Some(1), None));
    // Monitors that differ are neither on nor off.
    s.reg_set_dword("HKLM", &format!("{base}\\DELA0B1X_01"), "Acm", 0).unwrap();
    assert_eq!(scan_setting(&def, &s).state, SettingState::Custom);
    undo_setting(&def, &l, &s).unwrap();
    assert_eq!((at("SAM79ABHNAL1_00"), at("DELA0B1X_01")), (None, None));
}

// ── Windows Update ──────────────────────────────────────────────────────────

const WU_UX: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";
const WU_POL: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";

fn wu(id: &str) -> &'static SettingDefinition {
    catalog().iter().find(|d| d.id == id).unwrap()
}

#[test]
fn update_policy_switches_between_all_options_and_undoes_to_the_start() {
    let def = wu("wu_policy");
    let s = SandboxEnv::new();
    // The user's own values that no option owns.
    s.reg_set_dword("HKLM", WU_POL, "TargetReleaseVersion", 1).unwrap();
    s.reg_set_dword("HKLM", WU_POL, "ExcludeWUDriversInQualityUpdate", 1).unwrap();
    s.reg_set_dword("HKLM", WU_UX, "FlightSettingsMaxPauseDays", 35).unwrap();
    let before = snapshot(&s);
    assert_eq!(scan_setting(def, &s).state, SettingState::Option("normal".into()));
    let l = ledger();
    let ids: Vec<&str> = def.options.iter().map(|o| o.id.as_str()).collect();
    for a in &ids {
        for b in &ids {
            for id in [a, b] {
                apply_setting(def, &opt(id), &l, &s).unwrap_or_else(|e| panic!("{a}->{b}: {e}"));
                assert_eq!(scan_setting(def, &s).state, SettingState::Option(id.to_string()));
            }
            assert_eq!(s.reg_get_dword("HKLM", WU_POL, "TargetReleaseVersion"), Some(1));
            assert_eq!(s.reg_get_dword("HKLM", WU_POL, "ExcludeWUDriversInQualityUpdate"), Some(1));
        }
    }
    undo_setting(def, &l, &s).unwrap();
    assert_eq!(snapshot(&s), before);
}

#[test]
fn choosing_an_update_pause_again_does_not_restart_it() {
    let def = wu("wu_policy");
    let s = SandboxEnv::new();
    let l = ledger();
    apply_setting(def, &opt("paused_35"), &l, &s).unwrap();
    let before = snapshot(&s);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert_eq!(apply_setting(def, &opt("paused_35"), &l, &s).unwrap(), 0);
    assert_eq!(snapshot(&s), before);
}

#[test]
fn a_pause_chosen_in_windows_or_expired_is_not_taken_for_ours() {
    let def = wu("wu_policy");
    let s = SandboxEnv::new();
    let at = |days: i64| {
        (chrono::Utc::now() + chrono::Duration::days(days)).format("%Y-%m-%dT%H:%M:%SZ").to_string()
    };
    let pause = |from: i64, to: i64| {
        for (n, d) in [
            ("PauseFeatureUpdatesStartTime", from),
            ("PauseQualityUpdatesStartTime", from),
            ("PauseUpdatesStartTime", from),
            ("PauseFeatureUpdatesEndTime", to),
            ("PauseQualityUpdatesEndTime", to),
            ("PauseUpdatesExpiryTime", to),
        ] {
            s.reg_set_string("HKLM", WU_UX, n, &at(d), false, None).unwrap();
        }
    };
    pause(0, 7);
    assert_eq!(scan_setting(def, &s).state, SettingState::Custom, "a one-week pause");
    pause(-20, 15);
    assert_eq!(scan_setting(def, &s).state, SettingState::Option("paused_35".into()), "20 days in");
    pause(-40, -5);
    assert_eq!(scan_setting(def, &s).state, SettingState::Custom, "expired");
    s.reg_set_string("HKLM", WU_UX, "PauseUpdatesExpiryTime", "soon", false, None).unwrap();
    assert_eq!(scan_setting(def, &s).state, SettingState::Custom, "not a time");
}

#[test]
fn deferral_left_by_other_tools_is_not_called_normal() {
    let def = wu("wu_policy");
    let s = SandboxEnv::new();
    s.reg_set_dword("HKLM", WU_UX, "DeferFeatureUpdatesPeriodInDays", 365).unwrap();
    s.reg_set_dword("HKLM", WU_UX, "DeferQualityUpdatesPeriodInDays", 7).unwrap();
    let before = snapshot(&s);
    assert_eq!(scan_setting(def, &s).state, SettingState::Custom);
    let l = ledger();
    apply_setting(def, &opt("normal"), &l, &s).unwrap();
    assert_eq!(scan_setting(def, &s).state, SettingState::Option("normal".into()));
    undo_setting(def, &l, &s).unwrap();
    assert_eq!(snapshot(&s), before);
}

#[test]
fn managed_pcs_keep_their_update_policy() {
    let def = wu("wu_policy");
    for (path, name) in [(WU_POL, "WUServer"), (r"SOFTWARE\Microsoft\PolicyManager\current\device\Update", "AllowAutoUpdate")] {
        let s = SandboxEnv::new();
        s.reg_set_string("HKLM", path, name, "x", false, None).unwrap();
        assert!(matches!(scan_setting(def, &s).blocked, Some(Blocked::ManagedByPolicy(_))), "{name}");
        assert!(apply_setting(def, &opt("notify"), &ledger(), &s).is_err());
    }
}

#[test]
fn a_value_that_was_never_set_is_not_guessed() {
    let def = wu("wu_latest_early");
    let s = SandboxEnv::new();
    assert_eq!(scan_setting(def, &s).state, SettingState::NotSet);
    let l = ledger();
    apply_setting(def, &opt("off"), &l, &s).unwrap();
    assert_eq!(scan_setting(def, &s).state, SettingState::Option("off".into()));
    undo_setting(def, &l, &s).unwrap();
    assert_eq!(scan_setting(def, &s).state, SettingState::NotSet);
    s.reg_set_dword("HKLM", WU_UX, "IsContinuousInnovationOptedIn", 7).unwrap();
    assert_eq!(scan_setting(def, &s).state, SettingState::Custom);
}

#[test]
fn only_risky_options_are_risky() {
    use winblast0::core::wintune_catalog::SettingRisk;
    let risky: Vec<String> = catalog()
        .iter()
        .filter(|d| d.page == winblast0::core::wintune_catalog::Page::Update)
        .flat_map(|d| {
            d.options
                .iter()
                .filter(|o| d.risk_of(&opt(&o.id)) != SettingRisk::Normal)
                .map(|o| format!("{}/{}", d.id, o.id))
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        risky,
        ["wu_policy/paused_35", "wu_policy/paused_90", "wu_policy/paused_365", "wu_policy/off", "wu_notifications/none"]
    );
    // A risky option without any warning is refused.
    let bad = head("x", "")
        + "[[settings.options]]\nid = \"on\"\ntitle = \"on\"\nrisk = \"security\"\n[[settings.options.ops]]\n"
        + &dword("V", 1, "")
        + "\n"
        + &option("off", &[&dword("V", 0, "")]);
    assert!(parse_catalog(&[&bad]).is_err());
}

#[test]
fn settings_and_the_tweaks_that_bundle_them_share_values() {
    let tweaks = winblast0::core::risk::load_embedded_rules();
    for d in catalog() {
        if let Some(m) = &d.member_of {
            assert!(tweaks.iter().any(|t| &t.id == m), "{}: unknown tweak {m}", d.id);
        }
    }
    let t = tweaks.iter().find(|t| t.id == "harden_windows_update_ux_and_store").unwrap();
    let s = SandboxEnv::new();
    let l = ledger();
    apply_tweak_with(t, &l, &s).unwrap();
    for id in ["wu_drivers", "wu_auto_restart", "wu_store_updates"] {
        assert_eq!(scan_setting(wu(id), &s).state, SettingState::Option("off".into()), "{id}");
    }
    apply_setting(wu("wu_drivers"), &opt("on"), &l, &s).unwrap();
    assert_eq!(scan_single_tweak_with(&s, t, 26100, "Pro").current_state, TweakState::PartiallyOptimized);
    assert!(undo_tweak_with(&t.id, &l, &s).is_err(), "the newer choice is protected");
    undo_setting(wu("wu_drivers"), &l, &s).unwrap();
    undo_tweak_with(&t.id, &l, &s).unwrap();
}

// ── Privacy and security ────────────────────────────────────────────────────

/// Single switches of bundled tweaks (Phase 8).
fn is_member(d: &SettingDefinition) -> bool {
    ["edge_ai", "office_ai", "permissions", "visual_single", "hotkeys"].contains(&d.group.as_str())
}

fn privacy(id: &str) -> &'static SettingDefinition {
    catalog().iter().find(|d| d.id == id).unwrap_or_else(|| panic!("{id} missing"))
}

#[test]
fn every_planned_privacy_setting_is_in_the_catalog() {
    // PS-1..PS-14 of the plan (PS-3 is two settings).
    let ids: Vec<&str> = catalog()
        .iter()
        .filter(|d| d.page == winblast0::core::wintune_catalog::Page::Privacy && !is_member(d))
        .map(|d| d.id.as_str())
        .collect();
    for id in [
        "uac_level",
        "smart_app_control",
        "ps_policy_machine",
        "ps_policy_user",
        "app_source",
        "auto_maintenance",
        "lock_workstation",
        "notepad_ai",
        "store_suggestions",
        "share_suggestions",
        "get_started",
        "settings_home",
        "narrator_online",
        "narrator_scripting",
        "ads_suggestions",
        "wifi_hotspot_defaults",
        "copilot_key_pc",
        "vbs_locks",
    ] {
        assert!(ids.contains(&id), "{id}");
    }
    assert_eq!(ids.len(), 18);
}

#[test]
fn weakening_protection_always_needs_a_confirmation() {
    use winblast0::core::wintune_catalog::SettingRisk as R;
    let risk = |id: &str, o: &str| privacy(id).risk_of(&opt(o));
    for (id, o, want) in [
        ("uac_level", "never", R::Security),
        ("uac_level", "no_dim", R::Security),
        // From "always" this is a step down, so the bulk action must not take it.
        ("uac_level", "default", R::Security),
        ("uac_level", "always", R::Normal),
        ("uac_level", "password", R::Normal),
        ("ps_policy_machine", "bypass", R::Security),
        ("ps_policy_user", "unrestricted", R::Security),
        ("ps_policy_machine", "remote_signed", R::Expert),
        ("ps_policy_machine", "restricted", R::Normal),
        ("app_source", "anywhere", R::Security),
        ("app_source", "store_only", R::Expert),
        ("app_source", "prefer_store", R::Normal),
        ("lock_workstation", "off", R::Security),
        ("auto_maintenance", "off", R::Expert),
    ] {
        assert_eq!(risk(id, o), want, "{id} {o}");
    }
}

#[test]
fn account_control_is_not_offered_where_windows_ignores_it() {
    let sys = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";
    let uac = privacy("uac_level");
    for (name, off, on) in [("EnableLUA", 0, 1), ("TypeOfAdminApprovalMode", 2, 1)] {
        let s = SandboxEnv::new();
        s.reg_set_dword("HKLM", sys, name, on).unwrap();
        assert_eq!(scan_setting(uac, &s).blocked, None, "{name} = {on}");
        s.reg_set_dword("HKLM", sys, name, off).unwrap();
        assert!(matches!(scan_setting(uac, &s).blocked, Some(Blocked::ManagedByPolicy(_))), "{name}");
        assert!(apply_setting(uac, &opt("always"), &ledger(), &s).is_err());
    }
    // An unusual pair is not called one of ours.
    let s = SandboxEnv::new();
    s.reg_set_dword("HKLM", sys, "ConsentPromptBehaviorAdmin", 3).unwrap();
    assert_eq!(scan_setting(uac, &s).state, SettingState::Custom);
}

#[test]
fn smart_app_control_is_only_shown() {
    let def = privacy("smart_app_control");
    let s = SandboxEnv::new();
    let key = r"SYSTEM\CurrentControlSet\Control\CI\Policy";
    assert_eq!(scan_setting(def, &s).state, SettingState::NotSet);
    for (v, id) in [(0, "off"), (1, "on"), (2, "evaluation")] {
        s.reg_set_dword("HKLM", key, "VerifiedAndReputablePolicyState", v).unwrap();
        assert_eq!(scan_setting(def, &s).state, SettingState::Option(id.into()));
    }
    let before = snapshot(&s);
    for o in &def.options {
        let l = ledger();
        let e = apply_setting(def, &opt(&o.id), &l, &s).unwrap_err();
        assert!(e.to_string().contains("Windows itself"), "{e}");
        assert_eq!(open_rows(&l), 0);
    }
    assert_eq!(snapshot(&s), before);
    let wanted = SettingValues::from([(def.id.clone(), opt("off"))]);
    let (known, unknown) = split_known(catalog(), &wanted);
    assert!(known.is_empty() && unknown.contains_key(&def.id), "a profile cannot carry it");
}

#[test]
fn hiding_the_settings_home_page_keeps_every_other_page() {
    let def = privacy("settings_home");
    let path = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer";
    let name = "SettingsPageVisibility";
    let text = |s: &SandboxEnv| s.reg_get_string("HKLM", path, name, None).map(|v| v.value);
    let put = |s: &SandboxEnv, v: &str| s.reg_set_string("HKLM", path, name, v, false, None).unwrap();
    // From nothing, and back to nothing.
    let (s, l) = (SandboxEnv::new(), ledger());
    apply_setting(def, &opt("hide"), &l, &s).unwrap();
    assert_eq!(text(&s).as_deref(), Some("hide:home"));
    undo_setting(def, &l, &s).unwrap();
    assert_eq!(text(&s), None);
    // Existing lists, as this kind of value looks on real PCs.
    for raw in ["hide:cortana;windowsinsider;home;crossdevice;", "hide:Home", "hide:a;b", "hide:a;"] {
        let s = SandboxEnv::new();
        put(&s, raw);
        let l = ledger();
        for o in ["hide", "show", "hide"] {
            apply_setting(def, &opt(o), &l, &s).unwrap();
            assert_eq!(scan_setting(def, &s).state, SettingState::Option(o.into()), "{raw}");
        }
        undo_setting(def, &l, &s).unwrap();
        assert_eq!(text(&s).as_deref(), Some(raw));
    }
    // Another program hides a page in between: undo leaves that alone.
    let (s, l) = (SandboxEnv::new(), ledger());
    put(&s, "hide:a");
    apply_setting(def, &opt("hide"), &l, &s).unwrap();
    put(&s, "hide:a;home;theirs");
    undo_setting(def, &l, &s).unwrap();
    assert_eq!(text(&s).as_deref(), Some("hide:a;theirs"));
    let (s, l) = (SandboxEnv::new(), ledger());
    put(&s, "hide:home;a");
    apply_setting(def, &opt("show"), &l, &s).unwrap();
    put(&s, "hide:a;theirs");
    undo_setting(def, &l, &s).unwrap();
    assert_eq!(text(&s).as_deref(), Some("hide:a;theirs;home"));
    // The per-user policy hides pages too, so "show" would not be the truth.
    let s = SandboxEnv::new();
    s.reg_set_string("HKCU", path, name, "hide:home", false, None).unwrap();
    assert!(matches!(scan_setting(def, &s).blocked, Some(Blocked::ManagedByPolicy(_))));
    // An administrator's list of allowed pages is never edited.
    let s = SandboxEnv::new();
    put(&s, "showonly:about;home");
    assert!(matches!(scan_setting(def, &s).blocked, Some(Blocked::ManagedByPolicy(_))));
    assert!(apply_setting(def, &opt("hide"), &ledger(), &s).is_err());
    assert_eq!(text(&s).as_deref(), Some("showonly:about;home"));
}

#[test]
fn the_ads_switch_is_computed_and_undone_as_one() {
    let def = privacy("ads_suggestions");
    let cdm = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
    let s = SandboxEnv::new();
    assert_eq!(scan_setting(def, &s).state, SettingState::Option("show".into()));
    s.reg_set_dword("HKCU", cdm, "SoftLandingEnabled", 0).unwrap();
    assert_eq!(scan_setting(def, &s).state, SettingState::Custom);
    let before = snapshot(&s);
    let l = ledger();
    apply_setting(def, &opt("hide"), &l, &s).unwrap();
    assert_eq!(scan_setting(def, &s).state, SettingState::Option("hide".into()));
    // Showing again only turns on what was turned off: missing values already mean "show".
    apply_setting(def, &opt("show"), &l, &s).unwrap();
    assert_eq!(s.reg_get_dword("HKCU", cdm, "SoftLandingEnabled"), Some(1));
    undo_setting(def, &l, &s).unwrap();
    assert_eq!(snapshot(&s), before);
    assert_eq!(open_rows(&l), 0);
    // A tweak that hides one part later protects its own change.
    apply_setting(def, &opt("show"), &l, &s).unwrap();
    let mut t = tweak("later_tweak", "SoftLandingEnabled", 0);
    if let TweakAction::RegistryDword { path, .. } = &mut t.actions[0] {
        *path = cdm.into();
    }
    apply_tweak_with(&t, &l, &s).unwrap();
    assert!(undo_setting(def, &l, &s).is_err());
    undo_tweak_with(&t.id, &l, &s).unwrap();
    undo_setting(def, &l, &s).unwrap();
    assert_eq!(snapshot(&s), before);
}

#[test]
fn a_script_policy_from_group_policy_is_shown_as_managed() {
    let key = r"SOFTWARE\Policies\Microsoft\Windows\PowerShell";
    for hive in ["HKLM", "HKCU"] {
        let s = SandboxEnv::new();
        // Logging policies live under the same key and do not decide this.
        s.reg_set_dword(hive, &format!(r"{key}\ScriptBlockLogging"), "EnableScriptBlockLogging", 1).unwrap();
        for id in ["ps_policy_machine", "ps_policy_user"] {
            assert_eq!(scan_setting(privacy(id), &s).blocked, None);
        }
        s.reg_set_dword(hive, key, "EnableScripts", 1).unwrap();
        for id in ["ps_policy_machine", "ps_policy_user"] {
            assert!(scan_setting(privacy(id), &s).blocked.is_some(), "{hive} {id}");
        }
    }
}

#[test]
fn consent_mirrors_follow_their_tweaks_only_where_windows_has_them() {
    let cv = r"Software\Microsoft\Windows\CurrentVersion";
    let tweaks = winblast0::core::risk::load_embedded_rules();
    for (id, paths) in [
        ("disable_advertising_id", vec![(r"CPSS\Store\AdvertisingInfo", "Value", 1u32, 0u32)]),
        (
            "disable_typing_and_inking_telemetry",
            vec![
                (r"CPSS\Store\ImproveInkingAndTyping", "Value", 1, 0),
                (r"CPSS\Store\InkingAndTypingPersonalization", "Value", 1, 0),
            ],
        ),
        ("disable_telemetry_registry", vec![(r"Diagnostics\DiagTrack", "ShowedToastAtLevel", 3, 1)]),
    ] {
        let t = tweaks.iter().find(|t| t.id == id).unwrap();
        let (s, l) = (SandboxEnv::new(), ledger());
        apply_tweak_with(t, &l, &s).unwrap();
        let state = |s: &SandboxEnv| scan_single_tweak_with(s, t, 26100, "Pro").current_state;
        assert_eq!(state(&s), TweakState::AlreadyOptimized, "{id}");
        for (p, ..) in &paths {
            assert!(!s.reg_key_exists("HKCU", &format!(r"{cv}\{p}")), "{p} was created");
        }
        // Applied by an older version: the mirrors are still on.
        for (p, n, on, _) in &paths {
            s.reg_set_dword("HKCU", &format!(r"{cv}\{p}"), n, *on).unwrap();
        }
        assert_eq!(state(&s), TweakState::PartiallyOptimized, "{id}");
        assert_eq!(apply_tweak_with(t, &l, &s).unwrap(), paths.len());
        assert_eq!(state(&s), TweakState::AlreadyOptimized, "{id}");
        undo_tweak_with(id, &l, &s).unwrap();
        for (p, n, on, _) in &paths {
            assert_eq!(s.reg_get_dword("HKCU", &format!(r"{cv}\{p}"), n), Some(*on), "{p}");
        }
    }
}

// ── Notifications and sound ─────────────────────────────────────────────────

#[test]
fn every_planned_notification_and_sound_setting_is_in_the_catalog() {
    use winblast0::core::wintune_catalog::Page;
    let ids = |p: Page| -> Vec<&str> {
        catalog().iter().filter(|d| d.page == p).map(|d| d.id.as_str()).collect()
    };
    // NT-1..NT-13; SN-1..SN-5 (SN-2 and SN-3 are one setting) and the four-way ducking choice.
    assert_eq!(
        ids(Page::Notify),
        [
            "notify_all", "notify_sound", "notify_lock_screen", "notify_lock_calls", "notify_bell",
            "notify_duration", "notify_usb", "notify_capability", "notify_startup",
            "notify_maintenance", "notify_clock", "notify_location", "notify_defender",
        ]
    );
    assert_eq!(
        ids(Page::Sound),
        [
            "sound_ducking", "sound_voice_activation", "sound_narrator_duck",
            "sound_access_activation", "sound_access_warning",
        ]
    );
}

#[test]
fn hiding_security_notifications_asks_first_and_taste_has_no_recommendation() {
    use winblast0::core::wintune_catalog::{Page, SettingRisk};
    let d = privacy("notify_defender");
    assert_eq!(d.risk_of(&opt("none")), SettingRisk::Security);
    assert_eq!(d.risk_of(&opt("critical")), SettingRisk::Normal);
    let recommended: Vec<_> = catalog()
        .iter()
        .filter(|d| matches!(d.page, Page::Notify | Page::Sound))
        .filter_map(|d| Some((d.id.as_str(), d.recommended.as_deref()?)))
        .collect();
    assert_eq!(
        recommended,
        [
            ("notify_maintenance", "on"),
            ("notify_location", "on"),
            ("notify_defender", "all"),
            ("sound_voice_activation", "off"),
        ]
    );
}

#[test]
fn notification_policies_lock_their_settings_only_when_they_forbid() {
    let key = r"SOFTWARE\Policies\Microsoft\Windows\CurrentVersion\PushNotifications";
    for (value, id) in [
        ("NoToastApplicationNotification", "notify_all"),
        ("NoToastApplicationNotificationOnLockScreen", "notify_lock_screen"),
        ("NoToastApplicationNotificationOnLockScreen", "notify_lock_calls"),
    ] {
        let s = SandboxEnv::new();
        s.reg_set_dword("HKCU", key, value, 0).unwrap();
        assert_eq!(scan_setting(privacy(id), &s).blocked, None, "{id}");
        s.reg_set_dword("HKCU", key, value, 1).unwrap();
        assert!(scan_setting(privacy(id), &s).blocked.is_some(), "{id}");
    }
}

#[test]
fn ducking_choice_and_tweak_share_the_value() {
    let id = "disable_startup_sound_and_audio_ducking";
    let tweaks = winblast0::core::risk::load_embedded_rules();
    let t = tweaks.iter().find(|t| t.id == id).unwrap();
    let over = r"Software\Microsoft\Windows\CurrentVersion\EditionOverrides";
    let (s, l) = (SandboxEnv::new(), ledger());
    let state = |s: &SandboxEnv| scan_single_tweak_with(s, t, 26100, "Pro").current_state;
    let d = privacy("sound_ducking");
    assert_eq!(scan_setting(d, &s).state, SettingState::Option("less_80".into()));
    apply_tweak_with(t, &l, &s).unwrap();
    assert_eq!(scan_setting(d, &s).state, SettingState::Option("nothing".into()));
    assert!(!s.reg_key_exists("HKLM", over), "the edition key is not created");
    // Where Windows has it, the startup sound value there belongs to the tweak too.
    s.reg_set_dword("HKLM", over, "UserSetting_DisableStartupSound", 0).unwrap();
    assert_eq!(state(&s), TweakState::PartiallyOptimized);
    apply_tweak_with(t, &l, &s).unwrap();
    assert_eq!(state(&s), TweakState::AlreadyOptimized);
    apply_setting(d, &opt("less_50"), &l, &s).unwrap();
    assert_eq!(state(&s), TweakState::PartiallyOptimized);
    assert!(undo_tweak_with(id, &l, &s).is_err(), "the newer choice is protected");
    undo_setting(d, &l, &s).unwrap();
    undo_tweak_with(id, &l, &s).unwrap();
    assert_eq!(s.reg_get_dword("HKLM", over, "UserSetting_DisableStartupSound"), Some(0));
    assert_eq!(scan_setting(d, &s).state, SettingState::Option("less_80".into()));
}

// ── Gaming and performance ──────────────────────────────────────────────────

#[test]
fn every_planned_gaming_setting_is_in_the_catalog() {
    use winblast0::core::wintune_catalog::Page;
    let ids: Vec<&str> =
        catalog().iter().filter(|d| d.page == Page::Gaming && !is_member(d)).map(|d| d.id.as_str()).collect();
    // GP-1..GP-40.
    assert_eq!(
        ids,
        [
            "storage_temp", "storage_schedule", "storage_recycle", "storage_downloads",
            "storage_archive", "system_protection", "search_whole_fs", "alt_tab_tabs", "scrollbars", "search_webview", "auto_hdr",
            "auto_color", "games_gpu_priority", "visual_preset", "thumb_cache", "thumbnails", "drag_contents",
            "font_smoothing", "desktop_composition", "svc_spooler", "svc_cdp", "svc_pca", "svc_insider", "svc_phone",
            "svc_openxr", "svc_hotspot", "svc_sms", "svc_family", "svc_nfc", "svc_spot",
            "svc_rasman", "svc_rasauto", "svc_rdp", "svc_rdp_config", "svc_rdp_ports",
            "svc_biometric", "svc_text_input", "svc_telephony", "svc_sensor_monitor",
            "svc_sensor_data",
        ]
    );
}

#[test]
fn deleting_files_and_disabling_services_always_asks_first() {
    use winblast0::core::wintune_catalog::SettingRisk as R;
    let d = privacy("storage_downloads");
    for o in &d.options {
        let want = if o.id == "never" { R::Normal } else { R::Security };
        assert_eq!(d.risk_of(&opt(&o.id)), want, "{}", o.id);
    }
    for d in catalog().iter().filter(|d| d.group == "services") {
        assert_ne!(d.risk_of(&opt("disabled")), R::Normal, "{}", d.id);
        assert_eq!(d.risk_of(&opt("manual")), R::Normal, "{}", d.id);
        assert!(!d.unattend_safe, "{}", d.id);
    }
    assert_eq!(privacy("svc_family").risk_of(&opt("disabled")), R::Security);
}

#[test]
fn remote_desktop_services_are_locked_in_a_remote_session() {
    let s = full_sandbox();
    s.state_write().remote_session = true;
    for id in ["svc_rdp", "svc_rdp_config", "svc_rdp_ports"] {
        assert_eq!(scan_setting(privacy(id), &s).blocked, Some(Blocked::RemoteSession), "{id}");
        assert!(apply_setting(privacy(id), &opt("disabled"), &ledger(), &s).is_err());
    }
    assert_eq!(scan_setting(privacy("svc_spooler"), &s).blocked, None);
    s.state_write().remote_session = false;
    assert!(apply_setting(privacy("svc_rdp"), &opt("disabled"), &ledger(), &s).is_ok());
}

#[test]
fn services_that_are_not_installed_are_hidden_and_one_of_two_names_is_enough() {
    let s = full_sandbox();
    let d = privacy("svc_text_input");
    s.state_write().services.remove("tabletinputservice");
    let l = ledger();
    apply_setting(d, &opt("automatic"), &l, &s).unwrap();
    assert_eq!(s.get_service_start_type("TextInputManagementService"), Some(2));
    assert_eq!(s.get_service_start_type("TabletInputService"), None);
    undo_setting(d, &l, &s).unwrap();
    assert_eq!(s.get_service_start_type("TextInputManagementService"), Some(3));
    s.state_write().services.remove("textinputmanagementservice");
    assert_eq!(scan_setting(d, &s).state, SettingState::NotApplicable(NotApplicable::Missing));
}

#[test]
fn undo_keeps_a_delayed_automatic_start() {
    let s = full_sandbox();
    let key = r"SYSTEM\CurrentControlSet\Services\CDPSvc";
    s.state_write().services.insert("cdpsvc".into(), 2);
    s.reg_set_dword("HKLM", key, "DelayedAutostart", 1).unwrap();
    let (d, l) = (privacy("svc_cdp"), ledger());
    apply_setting(d, &opt("disabled"), &l, &s).unwrap();
    undo_setting(d, &l, &s).unwrap();
    assert_eq!(s.get_service_start_type("CDPSvc"), Some(2));
    assert_eq!(s.reg_get_dword("HKLM", key, "DelayedAutostart"), Some(1));
}

#[test]
fn the_visual_effects_preset_is_one_undo_and_shares_bits_with_the_tweak() {
    let d = privacy("visual_preset");
    let s = SandboxEnv::new();
    assert_eq!(scan_setting(d, &s).state, SettingState::Option("windows".into()));
    let before = snapshot(&s);
    let l = ledger();
    for o in ["performance", "appearance", "windows"] {
        apply_setting(d, &opt(o), &l, &s).unwrap();
        assert_eq!(scan_setting(d, &s).state, SettingState::Option(o.into()));
    }
    undo_setting(d, &l, &s).unwrap();
    assert_eq!(snapshot(&s), before);
    // Changing one effect elsewhere makes it Custom, and that change is protected.
    apply_setting(d, &opt("appearance"), &l, &s).unwrap();
    apply_setting(privacy("font_smoothing"), &opt("off"), &l, &s).unwrap();
    assert_eq!(scan_setting(d, &s).state, SettingState::Custom);
    assert!(undo_setting(d, &l, &s).is_err());
    undo_setting(privacy("font_smoothing"), &l, &s).unwrap();
    undo_setting(d, &l, &s).unwrap();
    assert_eq!(snapshot(&s), before);
}

#[test]
fn system_protection_is_switched_read_back_and_undone() {
    use winblast0::core::wintune_catalog::SettingRisk;
    let d = privacy("system_protection");
    assert_eq!(d.risk_of(&opt("off")), SettingRisk::Security);
    let (s, l) = (SandboxEnv::new(), ledger());
    apply_setting(d, &opt("off"), &l, &s).unwrap();
    assert_eq!(s.system_protection(), Some(false));
    assert_eq!(scan_setting(d, &s).state, SettingState::Option("off".into()));
    undo_setting(d, &l, &s).unwrap();
    assert_eq!(s.system_protection(), Some(true));
    assert_eq!(open_rows(&l), 0);
    // Unknown is not shown as off.
    s.state_write().system_protection = None;
    assert_eq!(scan_setting(d, &s).state, SettingState::NotApplicable(NotApplicable::Missing));
}

#[test]
fn smart_card_tweak_covers_the_helper_services_where_they_exist() {
    let id = "disable_smart_card_service";
    let tweaks = winblast0::core::risk::load_embedded_rules();
    let t = tweaks.iter().find(|t| t.id == id).unwrap();
    let key = |n: &str| format!(r"SYSTEM\CurrentControlSet\Services\{n}");
    let (s, l) = (SandboxEnv::new(), ledger());
    apply_tweak_with(t, &l, &s).unwrap();
    assert!(!s.reg_key_exists("HKLM", &key("SCPolicySvc")));
    for n in ["ScDeviceEnum", "SCPolicySvc"] {
        s.reg_set_dword("HKLM", &key(n), "Start", 3).unwrap();
    }
    assert_eq!(apply_tweak_with(t, &l, &s).unwrap(), 2);
    undo_tweak_with(id, &l, &s).unwrap();
    for n in ["ScDeviceEnum", "SCPolicySvc"] {
        assert_eq!(s.reg_get_dword("HKLM", &key(n), "Start"), Some(3), "{n}");
    }
}

// ── Single switches of bundled tweaks ───────────────────────────────────────

#[test]
fn every_member_switch_exists_and_belongs_to_a_tweak() {
    let count = |g: &str| catalog().iter().filter(|d| d.group == g).count();
    let counts = ["visual_single", "edge_ai", "office_ai", "permissions", "hotkeys"].map(count);
    assert_eq!(counts, [13, 12, 6, 4, 6]);
    assert!(catalog().iter().filter(|d| is_member(d)).all(|d| d.member_of.is_some()));
}

/// For every bundle: applying the tweak turns all its members off, and either may be undone first
/// as long as the newer change goes first.
#[test]
fn bundles_and_their_members_agree_and_undo_in_both_orders() {
    let tweaks = winblast0::core::risk::load_embedded_rules();
    let mut bundles: BTreeMap<&str, Vec<&SettingDefinition>> = BTreeMap::new();
    for d in catalog().iter().filter(|d| is_member(d)) {
        bundles.entry(d.member_of.as_deref().unwrap()).or_default().push(d);
    }
    assert_eq!(bundles.len(), 8);
    for (id, members) in bundles {
        let t = tweaks.iter().find(|t| t.id == id).unwrap_or_else(|| panic!("{id}"));
        let state = |s: &SandboxEnv| scan_single_tweak_with(s, t, 26100, "Pro").current_state;
        let (s, l) = (SandboxEnv::new(), ledger());
        let start = snapshot(&s);
        apply_tweak_with(t, &l, &s).unwrap();
        let applied = snapshot(&s);
        for d in &members {
            let last = d.options.last().unwrap().id.clone();
            assert_eq!(scan_setting(d, &s).state, SettingState::Option(last), "{id}/{}", d.id);
        }
        // A member changed later: the tweak is partial and protected until it is undone.
        for d in &members {
            apply_setting(d, &opt(&d.options[0].id), &l, &s).unwrap();
            assert_ne!(state(&s), TweakState::AlreadyOptimized, "{id}/{}", d.id);
            assert!(undo_tweak_with(id, &l, &s).is_err(), "{id}/{}", d.id);
            undo_setting(d, &l, &s).unwrap();
            assert_eq!(snapshot(&s), applied, "{id}/{}", d.id);
        }
        undo_tweak_with(id, &l, &s).unwrap();
        assert_eq!(snapshot(&s), start, "{id}");
        // The other way round: a member first, then the tweak.
        let d = members[0];
        apply_setting(d, &opt(&d.options.last().unwrap().id), &l, &s).unwrap();
        let member_only = snapshot(&s);
        apply_tweak_with(t, &l, &s).unwrap();
        undo_tweak_with(id, &l, &s).unwrap();
        assert_eq!(snapshot(&s), member_only, "{id}");
        undo_setting(d, &l, &s).unwrap();
        assert_eq!(snapshot(&s), start, "{id}");
    }
}

#[test]
fn hotkey_flags_change_one_bit_and_read_odd_values() {
    let d = privacy("hotkey_sticky");
    let path = r"Control Panel\Accessibility\StickyKeys";
    let get = |s: &SandboxEnv| s.reg_get_string("HKCU", path, "Flags", None).map(|v| v.value);
    let put = |s: &SandboxEnv, v: &str| s.reg_set_string("HKCU", path, "Flags", v, false, None).unwrap();
    for (raw, state, other, after) in
        [("510", "on", "off", "506"), ("506", "off", "on", "510"), ("2", "off", "on", "6"), ("4194", "off", "on", "4198")]
    {
        let (s, l) = (SandboxEnv::new(), ledger());
        put(&s, raw);
        assert_eq!(scan_setting(d, &s).state, SettingState::Option(state.into()), "{raw}");
        apply_setting(d, &opt(other), &l, &s).unwrap();
        assert_eq!(get(&s).as_deref(), Some(after));
        undo_setting(d, &l, &s).unwrap();
        assert_eq!(get(&s).as_deref(), Some(raw));
    }
    let s = SandboxEnv::new();
    assert_eq!(scan_setting(d, &s).state, SettingState::Option("on".into()));
    put(&s, "not a number");
    assert_eq!(scan_setting(d, &s).state, SettingState::Custom);
    assert!(apply_setting(d, &opt("off"), &ledger(), &s).is_err());
    assert_eq!(get(&s).as_deref(), Some("not a number"));
}

// ── Failures ────────────────────────────────────────────────────────────────

#[test]
fn a_value_windows_ignores_is_reported_and_undone() {
    let def = one(&(head("x", "")
        + &option("on", &[&dword("First", 1, ""), &dword("V", 1, "")])
        + &option("off", &[&dword("First", 0, ""), &dword("V", 0, "")])));
    let s = SandboxEnv::new();
    s.reg_set_dword("HKCU", KEY, "First", 0).unwrap();
    s.reg_set_dword("HKCU", KEY, "V", 0).unwrap();
    s.state_write().ignored_writes.insert(SandboxEnv::reg_key("HKCU", KEY, "V"));
    let before = snapshot(&s);
    let l = ledger();
    let err = apply_setting(&def, &opt("on"), &l, &s).unwrap_err().to_string();
    assert!(err.contains("did not keep"), "{err}");
    assert_eq!(snapshot(&s), before);
    assert_eq!(open_rows(&l), 0);
}

#[test]
fn a_failure_halfway_restores_everything() {
    let bit = "type = \"bit\"\nkey = 'HKCU\\Software\\WinBlast0Test\\Tune'\nname = \"Mask\"\nbyte = 9\nmin_length = 10\nmask = 1\nbits = 1";
    let nobit = bit.replace("bits = 1", "bits = 0");
    let def = one(&(head("x", "")
        + &option("on", &[&dword("V", 1, ""), bit])
        + &option("off", &[&dword("V", 0, ""), &nobit])));
    let s = SandboxEnv::new();
    s.reg_set_dword("HKCU", KEY, "V", 0).unwrap();
    s.reg_set_binary("HKCU", KEY, "Mask", &[0, 0]).unwrap(); // too short: second step fails
    let before = snapshot(&s);
    let l = ledger();
    assert!(apply_setting(&def, &opt("on"), &l, &s).is_err());
    assert_eq!(snapshot(&s), before);
    assert_eq!(open_rows(&l), 0);
}

#[test]
fn a_refused_write_leaves_no_undo_row() {
    let def = simple("x");
    let s = SandboxEnv::new();
    let l = ledger();
    s.state_write().inject_next_error = Some("access denied".into());
    assert!(apply_setting(&def, &opt("on"), &l, &s).is_err());
    assert_eq!(open_rows(&l), 0);
    assert_eq!(scan_setting(&def, &s).state, SettingState::Option("off".into()));
}

#[test]
fn wrong_values_are_refused() {
    let def = simple("x");
    let s = SandboxEnv::new();
    let l = ledger();
    assert!(apply_setting(&def, &opt("nope"), &l, &s).is_err());
    assert!(apply_setting(&def, &SettingValue::Power { ac: Some(1), dc: None }, &l, &s).is_err());
    let power = catalog().iter().find(|d| d.kind == Kind::Power).unwrap();
    s.write_power_setting_index(None, DISPLAY_SUB, DISPLAY_SET, Some(600), Some(300), false).unwrap();
    assert!(apply_setting(power, &opt("on"), &l, &s).is_err());
    assert!(apply_setting(power, &SettingValue::Power { ac: None, dc: None }, &l, &s).is_err());
    assert_eq!(l.get_history().unwrap().len(), 0);
}

// ── Power ───────────────────────────────────────────────────────────────────

#[test]
fn power_values_per_side_range_and_plan() {
    let def = catalog().iter().find(|d| d.id == "power_display_off").unwrap();
    let s = SandboxEnv::new();
    let l = ledger();
    assert_eq!(scan_setting(def, &s).state, SettingState::NotApplicable(NotApplicable::Missing));
    s.write_power_setting_index(None, DISPLAY_SUB, DISPLAY_SET, Some(600), Some(300), false).unwrap();
    let before = snapshot(&s);
    let ac_only = |v| SettingValue::Power { ac: Some(v), dc: None };

    s.state_write().power_infos.insert(
        DISPLAY_SET.into(),
        winblast0::hardware::power::PowerSettingInfo { range: Some((0, 18000)), ..Default::default() },
    );
    assert!(apply_setting(def, &ac_only(18001), &l, &s).is_err(), "limits are never widened");
    assert_eq!(snapshot(&s), before);

    apply_setting(def, &ac_only(900), &l, &s).unwrap();
    assert_eq!(scan_setting(def, &s).state, SettingState::Power { ac: Some(900), dc: Some(300) });

    // A side that cannot be read is not shown as the other side and cannot be changed.
    s.state_write().power_unreadable.insert(DISPLAY_SET.into(), (false, true));
    assert_eq!(scan_setting(def, &s).state, SettingState::Power { ac: Some(900), dc: None });
    assert!(apply_setting(def, &SettingValue::Power { ac: None, dc: Some(60) }, &l, &s).is_err());
    s.state_write().power_unreadable.clear();

    // Undo goes to the plan that was changed, even if another plan is active now.
    s.set_active_power_scheme("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c").unwrap();
    undo_setting(def, &l, &s).unwrap();
    assert_eq!(s.read_power_setting_index(Some(BALANCED), DISPLAY_SUB, DISPLAY_SET).unwrap(), (600, 300));
}

const CPU_SUB: &str = "54533251-82be-4824-96c1-47b60b740d00";

fn power_def(id: &str) -> &'static SettingDefinition {
    catalog().iter().find(|d| d.id == id).unwrap_or_else(|| panic!("{id}"))
}

fn ac_dc(ac: u32, dc: u32) -> SettingValue {
    SettingValue::Power { ac: Some(ac), dc: Some(dc) }
}

fn seed(s: &SandboxEnv, id: &str, ac: u32, dc: u32) {
    let p = power_def(id).power.as_ref().unwrap();
    s.write_power_setting_index(None, &p.subgroup, &p.setting, Some(ac), Some(dc), false).unwrap();
}

#[test]
fn every_planned_power_setting_is_in_the_catalog() {
    // PW-1..36 and P-PW1..11 of the plan.
    let power = catalog().iter().filter(|d| d.page == winblast0::core::wintune_catalog::Page::Power);
    assert_eq!(power.clone().count(), 47);
    let mut guids = std::collections::HashSet::new();
    for d in power {
        if let Some(p) = &d.power {
            for g in std::iter::once(&p.setting).chain(&p.also) {
                assert!(guids.insert(g.clone()), "{}: {g} used twice", d.id);
            }
        }
    }
}

#[test]
fn p_core_variants_move_together_and_undo_exactly() {
    let def = power_def("power_parking_min");
    let p = def.power.as_ref().unwrap();
    let s = SandboxEnv::new(); // has class 0 and class 1 parking values
    let before = snapshot(&s);
    let l = ledger();
    apply_setting(def, &ac_dc(30, 20), &l, &s).unwrap();
    for g in std::iter::once(&p.setting).chain(&p.also) {
        assert_eq!(s.read_power_setting_index(None, CPU_SUB, g).unwrap(), (30, 20), "{g}");
    }
    assert_eq!(open_rows(&l), 2, "one undo row per variant");
    undo_setting(def, &l, &s).unwrap();
    assert_eq!(snapshot(&s), before);
    // A CPU without P-core variants only has the main setting.
    s.state_write().power_settings.retain(|k, _| !p.also.contains(&k.2));
    apply_setting(def, &ac_dc(40, 40), &l, &s).unwrap();
    assert!(s.read_power_setting_index(None, CPU_SUB, &p.also[0]).is_err());
    undo_setting(def, &l, &s).unwrap();
}

#[test]
fn battery_levels_keep_their_order() {
    let s = SandboxEnv::new();
    let l = ledger();
    seed(&s, "power_bat_critical_level", 5, 5);
    seed(&s, "power_bat_reserve_level", 7, 7);
    seed(&s, "power_bat_low_level", 10, 10);
    let before = snapshot(&s);
    for (id, v) in [
        ("power_bat_critical_level", ac_dc(8, 5)),
        ("power_bat_reserve_level", ac_dc(7, 4)),
        ("power_bat_reserve_level", ac_dc(11, 7)),
        ("power_bat_low_level", ac_dc(10, 6)),
    ] {
        assert!(apply_setting(power_def(id), &v, &l, &s).is_err(), "{id} {v:?}");
    }
    assert_eq!(snapshot(&s), before);
    apply_setting(power_def("power_bat_low_level"), &ac_dc(20, 20), &l, &s).unwrap();
    apply_setting(power_def("power_bat_reserve_level"), &ac_dc(20, 7), &l, &s).unwrap();
}

#[test]
fn the_cooling_mode_owns_its_levers() {
    use winblast0::executor::engine::undo_tweak_under_cooling_mode;
    use winblast0::hardware::thermal_modes::{apply_lever, restore_originals, Lever, StepStatus, ThermalMode, PERFEPP};
    let def = power_def("power_cpu_epp");
    let s = SandboxEnv::new();
    let l = ledger();
    seed(&s, "power_cpu_epp", 50, 60);
    let scheme = s.get_active_power_scheme().unwrap();
    // A value chosen here, then a cooling mode on top.
    apply_setting(def, &ac_dc(40, 40), &l, &s).unwrap();
    assert_eq!(apply_lever(&s, &l, ThermalMode::Silent, Lever::Epp, Some(&scheme)), StepStatus::Applied);
    assert!(apply_setting(def, &ac_dc(10, 10), &l, &s).is_err());
    assert!(undo_setting(def, &l, &s).is_err(), "undo would pull the value from under the mode");
    assert_eq!(s.read_power_setting_index(None, CPU_SUB, PERFEPP).unwrap(), (85, 85));
    // On another plan the mode owns nothing.
    s.set_active_power_scheme("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c").unwrap();
    seed(&s, "power_cpu_epp", 1, 1);
    apply_setting(def, &ac_dc(2, 2), &l, &s).unwrap();
    s.set_active_power_scheme(&scheme).unwrap();
    // Balanced gives the chosen value back; after that everything is free again.
    restore_originals(&s, &l);
    assert_eq!(s.read_power_setting_index(None, CPU_SUB, PERFEPP).unwrap(), (40, 40));
    undo_setting(def, &l, &s).unwrap();
    assert_eq!(s.read_power_setting_index(None, CPU_SUB, PERFEPP).unwrap(), (50, 60));

    // The mode itself may still undo a tweak below its levers, as before.
    let mut t = tweak("epp_tweak", "unused", 1);
    t.actions = vec![TweakAction::PowerCfgSetting {
        subgroup_guid: CPU_SUB.into(),
        setting_guid: PERFEPP.into(),
        scheme_guid: None,
        optimized_ac: 0,
        optimized_dc: 0,
        default_ac: 50,
        default_dc: 60,
        scope: Default::default(),
        unhide_attribute: false,
    }];
    apply_tweak_with(&t, &l, &s).unwrap();
    apply_lever(&s, &l, ThermalMode::Cool, Lever::Epp, Some(&scheme));
    assert!(undo_tweak_with(&t.id, &l, &s).is_err());
    assert_eq!(undo_tweak_under_cooling_mode(&t.id, &l, &s).unwrap(), Some(1));
}

#[test]
fn parking_page_changes_protect_newer_parking_settings() {
    let def = power_def("power_parking_min");
    let s = SandboxEnv::new();
    let l = ledger();
    let snap = s.capture_parking_snapshot().unwrap();
    l.record_change("cpu_unpark", "CoreParking:AllLogicalCores", &snap.serialize(), "unparked").unwrap();
    s.unpark_all_cores().unwrap();
    apply_setting(def, &ac_dc(30, 30), &l, &s).unwrap();
    let row = l.get_history().unwrap().into_iter().find(|e| e.tweak_id == "cpu_unpark").unwrap();
    assert!(rollback_entry_with(&row, &l, &s).is_err());
    undo_setting(def, &l, &s).unwrap();
    rollback_entry_with(&row, &l, &s).unwrap();
}

#[test]
fn leftover_plan_values_and_missing_hardware_are_not_available() {
    use winblast0::hardware::power::{PowerCapabilities, PowerSettingInfo};
    let s = SandboxEnv::new();
    seed(&s, "power_sleep_after", 0, 600);
    seed(&s, "power_hybrid_sleep", 1, 1);
    seed(&s, "power_hibernate_after", 0, 0);
    seed(&s, "power_button_action", 3, 3);
    seed(&s, "power_sleep_button", 1, 1);
    let state = |id: &str| scan_setting(power_def(id), &s).state;
    assert!(matches!(state("power_sleep_after"), SettingState::Power { .. }));
    // Modern Standby: sleep yes, hybrid sleep no. Hibernation off.
    s.state_write().power_caps =
        Some(PowerCapabilities { sleep: true, power_button: true, ..Default::default() });
    assert!(matches!(state("power_sleep_after"), SettingState::Power { .. }));
    assert_eq!(state("power_hybrid_sleep"), SettingState::NotApplicable(NotApplicable::NoSleep));
    assert_eq!(state("power_hibernate_after"), SettingState::NotApplicable(NotApplicable::NoHibernation));
    assert!(matches!(state("power_button_action"), SettingState::Power { .. }));
    assert_eq!(state("power_sleep_button"), SettingState::NotApplicable(NotApplicable::NoButton));
    // The plan still holds a value, but Windows no longer describes the setting.
    let guid = power_def("power_button_action").power.as_ref().unwrap().setting.clone();
    s.state_write().power_infos.insert(guid, PowerSettingInfo::default());
    assert_eq!(state("power_button_action"), SettingState::NotApplicable(NotApplicable::Missing));
}

// ── Shared values ───────────────────────────────────────────────────────────

#[test]
fn undo_refuses_to_destroy_a_newer_change_of_another_owner() {
    let s = SandboxEnv::new();
    let l = ledger();
    let t = tweak("a_tweak", "V", 1);
    let def = simple("x");

    apply_tweak_with(&t, &l, &s).unwrap(); // absent -> 1
    apply_setting(&def, &opt("off"), &l, &s).unwrap(); // 1 -> 0
    let err = undo_tweak_with(&t.id, &l, &s).unwrap_err().to_string();
    assert!(err.contains("T x") || err.contains('x'), "names the owner: {err}");
    assert_eq!(s.reg_get_dword("HKCU", KEY, "V"), Some(0), "nothing was undone");
    let first = l.get_history().unwrap().into_iter().find(|e| e.tweak_id == t.id).unwrap();
    assert!(rollback_entry_with(&first, &l, &s).is_err(), "single rows are guarded too");

    // In the right order both come off.
    undo_setting(&def, &l, &s).unwrap();
    assert_eq!(s.reg_get_dword("HKCU", KEY, "V"), Some(1));
    undo_tweak_with(&t.id, &l, &s).unwrap();
    assert_eq!(s.reg_get_dword("HKCU", KEY, "V"), None);

    // The other way round: a tweak on top of a setting.
    apply_setting(&def, &opt("on"), &l, &s).unwrap();
    let t2 = tweak("b_tweak", "v", 7); // value names are case-insensitive
    apply_tweak_with(&t2, &l, &s).unwrap();
    assert!(undo_setting(&def, &l, &s).is_err());
    undo_tweak_with(&t2.id, &l, &s).unwrap();
    undo_setting(&def, &l, &s).unwrap();
    assert_eq!(s.reg_get_dword("HKCU", KEY, "V"), None);
}

#[test]
fn a_refused_undo_changes_nothing_at_all() {
    let s = SandboxEnv::new();
    let l = ledger();
    let mut t = tweak("two", "V", 1);
    t.actions.extend(tweak("two", "W", 1).actions);
    apply_tweak_with(&t, &l, &s).unwrap();
    apply_tweak_with(&tweak("later", "V", 5), &l, &s).unwrap();
    let before = snapshot(&s);
    assert!(undo_tweak_with("two", &l, &s).is_err());
    assert_eq!(snapshot(&s), before, "the unrelated value W must not be undone either");
}

#[test]
fn undoing_a_batch_that_shares_a_value_works_in_any_order() {
    for order in [["one", "two"], ["two", "one"]] {
        let s = SandboxEnv::new();
        let l = ledger();
        s.reg_set_dword("HKCU", KEY, "V", 42).unwrap();
        for (id, v) in [("one", 1), ("two", 2), ("one", 3)] {
            apply_tweak_with(&tweak(id, "V", v), &l, &s).unwrap();
        }
        let ids: Vec<String> = order.map(String::from).to_vec();
        assert_eq!(undo_or_reset_tweaks_by_id_with(&ids, &[], &l, &s).unwrap(), 3);
        assert_eq!(s.reg_get_dword("HKCU", KEY, "V"), Some(42));
    }
}

#[test]
fn different_entries_bits_and_values_do_not_block_each_other() {
    let entry = |e: &str, v: u8| {
        format!("type = \"entry\"\nkey = 'HKCU\\{KEY}'\nname = \"Pairs\"\nentry = \"{e}\"\nvalue = \"{v}\"")
    };
    let bit = |mask: u8, on: bool| {
        format!("type = \"bit\"\nkey = 'HKCU\\{KEY}'\nname = \"Mask\"\nbyte = 0\nmin_length = 1\nmask = {mask}\nbits = {}", if on { mask } else { 0 })
    };
    let make = |id: &str, e: &str, mask: u8| {
        one(&(head(id, "")
            + &option("on", &[&entry(e, 1), &bit(mask, true)])
            + &option("off", &[&entry(e, 0), &bit(mask, false)])))
    };
    let (a, b) = (make("aa", "A", 1), make("bb", "B", 2));
    let s = SandboxEnv::new();
    s.reg_set_string("HKCU", KEY, "Pairs", "A=0;B=0;", false, None).unwrap();
    s.reg_set_binary("HKCU", KEY, "Mask", &[0]).unwrap();
    let l = ledger();
    apply_setting(&a, &opt("on"), &l, &s).unwrap();
    apply_setting(&b, &opt("on"), &l, &s).unwrap();
    undo_setting(&a, &l, &s).unwrap();
    assert_eq!(s.reg_get_string("HKCU", KEY, "Pairs", None).unwrap().value, "A=0;B=1;");
    assert_eq!(s.reg_get_binary("HKCU", KEY, "Mask").unwrap(), vec![2]);
    // The same entry from another owner does block.
    let a2 = make("cc", "a", 4);
    apply_setting(&a, &opt("on"), &l, &s).unwrap();
    apply_setting(&a2, &opt("off"), &l, &s).unwrap();
    assert!(undo_setting(&a, &l, &s).is_err());
}

// ── Sharing ─────────────────────────────────────────────────────────────────

fn sample_values() -> SettingValues {
    [
        ("wu_metered_download".to_string(), opt("on")),
        ("power_display_off".to_string(), SettingValue::Power { ac: Some(900), dc: Some(120) }),
        ("from_the_future".to_string(), opt("x")),
        ("wu_bad_option".to_string(), opt("")),
    ]
    .into_iter()
    .collect()
}

#[test]
fn preset_packages_carry_settings() {
    let meta = PresetMetadata {
        title: "t".into(),
        author: "a".into(),
        description: String::new(),
        created_at: 0,
        category: PresetCategory::Gaming,
    };
    let mut pkg =
        PresetPackage::new(meta, PresetGuards::default(), vec!["disable_diagtrack".into()], BTreeMap::new())
            .unwrap();
    let old = pkg.encode().unwrap();
    assert!(PresetPackage::decode(&old, SignaturePolicy::AllowUnsigned).unwrap().settings().is_empty());
    pkg.set_settings(&sample_values()).unwrap();
    let back = PresetPackage::decode(&pkg.encode().unwrap(), SignaturePolicy::AllowUnsigned).unwrap();
    assert_eq!(back.settings(), sample_values());
    assert_eq!(back.tweak_ids, pkg.tweak_ids);
    // Setting again replaces, not adds.
    pkg.set_settings(&SettingValues::new()).unwrap();
    assert!(pkg.settings().is_empty());
}

#[test]
fn the_preset_dry_run_covers_settings() {
    let meta = PresetMetadata {
        title: "t".into(),
        author: "a".into(),
        description: String::new(),
        created_at: 0,
        category: PresetCategory::Custom,
    };
    let mut pkg =
        PresetPackage::new(meta, PresetGuards::default(), vec![], BTreeMap::new()).unwrap();
    pkg.set_settings(&sample_values()).unwrap();
    let s = SandboxEnv::new();
    let r = winblast0::backup::preset_sharing::simulate_preset_dry_run(&pkg, &[], &s).unwrap();
    assert_eq!(r.setting_diffs.len(), 1);
    assert_eq!(r.setting_diffs[0].id, "wu_metered_download");
    assert_eq!(r.setting_diffs[0].original, Some(opt("off")));
    // Two unknown, and the display setting this sandbox does not have.
    assert_eq!(r.skipped_settings.len(), 3);
}

#[test]
fn profiles_carry_settings_and_old_profiles_still_load() {
    let dir = std::env::temp_dir();
    let p = dir.join(format!("wintune_{}.wb0", uuid::Uuid::new_v4()));
    export_profile_with_settings(&p, &["t1".to_string()], &sample_values()).unwrap();
    let back = import_profile_with_settings(&p).unwrap();
    assert_eq!(back.settings, sample_values());
    assert_eq!(import_profile(&p).unwrap(), vec!["t1".to_string()]);
    std::fs::write(
        &p,
        r#"{"name":"n","description":"","created_at":"","winblast_version":"1.7.2","selected_tweak_ids":["t2"]}"#,
    )
    .unwrap();
    let old = import_profile_with_settings(&p).unwrap();
    assert!(old.settings.is_empty() && old.selected_tweak_ids == ["t2"]);
    let _ = std::fs::remove_file(&p);
}

#[test]
fn importing_lists_unknown_values_and_applies_the_rest() {
    let (known, unknown) = split_known(catalog(), &sample_values());
    assert_eq!(known.len(), 2);
    assert_eq!(unknown.len(), 2);
    let s = SandboxEnv::new();
    let l = ledger();
    // The display setting does not exist in this sandbox: it fails, the other one is applied.
    let r = apply_imported(catalog(), &sample_values(), &l, &s);
    assert_eq!(r.applied, ["wu_metered_download"]);
    assert_eq!(r.failed.len(), 1);
    assert_eq!(r.unknown, ["from_the_future", "wu_bad_option"]);
}

#[test]
fn only_marked_settings_reach_the_setup_file() {
    let hklm = |v: u32| {
        format!("type = \"dword\"\nkey = 'HKLM\\SOFTWARE\\WinBlast0Test'\nname = \"SetupV\"\nvalue = {v}")
    };
    let make = |safe: bool| {
        one(&(head("x", &format!("unattend_safe = {safe}"))
            + &option("on", &[&hklm(1)])
            + &option("off", &[&hklm(0)])))
    };
    let values: SettingValues = [("x".to_string(), opt("on"))].into_iter().collect();
    assert!(unattend_tweaks(&[make(false)], &values).is_empty());
    let tweaks = unattend_tweaks(&[make(true)], &values);
    let refs: Vec<&TweakDefinition> = tweaks.iter().collect();
    let xml = generate_autounattend_xml(&UnattendOptions::default(), &refs);
    assert!(xml.contains("SetupV"));
    // Of the sample only the metered setting is marked; power values and times never are.
    let ids: Vec<String> =
        unattend_tweaks(catalog(), &sample_values()).into_iter().map(|t| t.id).collect();
    assert_eq!(ids, ["setting:wu_metered_download"]);
    assert!(catalog().iter().all(|d| !d.unattend_safe || d.kind == Kind::Choice));
}
