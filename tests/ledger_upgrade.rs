//! Undo histories written by 1.7.1, 1.8.0 and 1.9.0 still undo exactly after the 2.0 ledger
//! upgrade (version 3).
//!
//! Each fixture under `tests/fixtures/ledger/<version>/` was made by that release's own code
//! (built from its git tag): it applied the whole catalog of that release on its sandbox and saved
//! its ledger plus the registry and services before and after. Here the current code opens that
//! ledger (which upgrades it), starts from the saved "after" state, undoes every row, and must
//! reach the saved "before" state byte for byte.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use winblast0::backend::{SandboxEnv, SystemBackend};
use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::reg_helpers::RegRawSnapshot;
use winblast0::executor::engine::rollback_entry_with;

type Key = (String, String, String);

fn fixture(version: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("ledger").join(version)
}

/// `hive \t path \t name \t type \t hex` lines.
fn read_registry(path: &Path) -> BTreeMap<Key, (u32, String)> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            assert_eq!(f.len(), 5, "bad line {l:?}");
            ((f[0].into(), f[1].into(), f[2].into()), (f[3].parse().unwrap(), f[4].into()))
        })
        .collect()
}

fn read_services(path: &Path) -> BTreeMap<String, u32> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let (name, start) = l.split_once('\t').unwrap();
            (name.to_string(), start.parse().unwrap())
        })
        .collect()
}

/// Values the old release never wrote into its own history, so no undo can bring them back.
///
/// 1.7.1: its sandbox seeded `DirectXUserGlobalSettings` as a DWORD (from the old windowed-games
/// tweak), and its text-entry tweak recorded that value as absent (`__VAL_ABSENT__`, ledger row
/// 315) because it did not read DWORDs. Undo follows the history and removes it. On a real PC the
/// value is text or missing, never this DWORD. Everything else of 1.7.1 must match exactly.
fn lost_by(version: &str, key: &Key) -> bool {
    version == "1.7.1"
        && key.0 == "HKCU"
        && key.1.eq_ignore_ascii_case(r"software\microsoft\directx\usergpupreferences")
        && key.2.eq_ignore_ascii_case("directxuserglobalsettings")
}

fn check(version: &str) {
    let dir = fixture(version);
    let before = read_registry(&dir.join("registry_before.tsv"));
    let after = read_registry(&dir.join("registry_after.tsv"));
    let svc_before = read_services(&dir.join("services_before.tsv"));
    let svc_after = read_services(&dir.join("services_after.tsv"));
    assert!(after.len() > 100 && before != after, "{version}: the fixture holds real changes");

    // Work on a copy: the fixture itself stays version 2.
    let tmp = std::env::temp_dir().join(format!("wb0-ledger-upgrade-{version}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let db = tmp.join("winblast0_ledger.db");
    std::fs::copy(dir.join("ledger.db"), &db).unwrap();
    let ledger = StateLedger::new(&db).unwrap();
    let history = ledger.get_history().unwrap();
    assert!(history.len() > 200, "{version}: {} rows", history.len());

    // The PC as that release left it.
    let sbx = SandboxEnv::new();
    for ((h, p, n), (reg_type, hex)) in &after {
        sbx.reg_set_raw(h, p, n, &RegRawSnapshot { reg_type: *reg_type, hex_bytes: hex.clone() }).unwrap();
    }
    sbx.inner.write().unwrap().services = svc_after.into_iter().collect();

    // Undo everything, newest first, as the History page does.
    let mut failures = Vec::new();
    for entry in &history {
        if entry.rolled_back || !entry.is_reversible() {
            continue;
        }
        if let Err(e) = rollback_entry_with(entry, &ledger, &sbx) {
            failures.push(format!("{} {}: {e}", entry.tweak_id, entry.action_type));
        }
    }
    assert!(failures.is_empty(), "{version}: undo failed for\n{}", failures.join("\n"));

    // Every value that release changed is back exactly; values it created are gone again.
    let mut wrong = Vec::new();
    for key in before.keys().chain(after.keys()) {
        if before.get(key) == after.get(key) {
            continue;
        }
        if lost_by(version, key) {
            continue;
        }
        let now = sbx.reg_get_raw(&key.0, &key.1, &key.2).map(|r| (r.reg_type, r.hex_bytes));
        if now.as_ref() != before.get(key) {
            wrong.push(format!("{key:?}: before {:?}, after undo {now:?}", before.get(key)));
        }
    }
    let services_now = sbx.inner.read().unwrap().services.clone();
    for (name, start) in &svc_before {
        if services_now.get(name) != Some(start) {
            wrong.push(format!("service {name}: before {start}, after undo {:?}", services_now.get(name)));
        }
    }
    assert!(wrong.is_empty(), "{version}: {} values not restored:\n{}", wrong.len(), wrong.join("\n"));

    drop(ledger);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn history_from_1_7_1_undoes_exactly() {
    check("1.7.1");
}

#[test]
fn history_from_1_8_0_undoes_exactly() {
    check("1.8.0");
}

#[test]
fn history_from_1_9_0_undoes_exactly() {
    check("1.9.0");
}
