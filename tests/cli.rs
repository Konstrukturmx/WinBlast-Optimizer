//! The command line (`winblast0 cli ...`, 2.0 M3) against the sandbox: scan, apply with read-back,
//! dry run, expert refusal, undo, export, usage errors, the administrator check, texts.

use serde_json::Value;
use winblast0::backend::{SandboxEnv, SystemBackend};
use winblast0::backup::state_ledger::{Readback, StateLedger};
use winblast0::cli::{run, EXIT_FAILED, EXIT_NEEDS_ADMIN, EXIT_OK, EXIT_USAGE};
use winblast0::core::i18n::Language;
use winblast0::core::risk::{load_embedded_rules, TweakDefinition};

const IDS: [&str; 3] = ["menu_show_delay", "disable_taskbar_task_view", "disable_taskbar_people_button"];

struct Out {
    code: i32,
    out: String,
    err: String,
}

fn cli_in(lang: Language, sbx: &SandboxEnv, args: &[&str]) -> Out {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, sbx, &sbx.default_ledger_path(), lang, &mut out, &mut err);
    Out { code, out: String::from_utf8(out).unwrap(), err: String::from_utf8(err).unwrap() }
}

fn cli(sbx: &SandboxEnv, args: &[&str]) -> Out {
    cli_in(Language::English, sbx, args)
}

fn sandbox() -> (SandboxEnv, Vec<TweakDefinition>) {
    let tweaks = load_embedded_rules();
    let sbx = SandboxEnv::new();
    sbx.seed_all_tweaks(&tweaks);
    (sbx, tweaks)
}

fn scan_json(sbx: &SandboxEnv) -> Vec<Value> {
    let r = cli(sbx, &["scan", "--json"]);
    assert_eq!(r.code, EXIT_OK, "{}", r.err);
    serde_json::from_str::<Value>(&r.out).unwrap().as_array().unwrap().clone()
}

fn state_of(sbx: &SandboxEnv, id: &str) -> String {
    scan_json(sbx).iter().find(|r| r["id"] == id).unwrap_or_else(|| panic!("{id} in the scan"))["state"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn scan_prints_a_summary_and_one_line_per_tweak() {
    let (sbx, tweaks) = sandbox();
    let r = cli(&sbx, &["scan"]);
    assert_eq!(r.code, EXIT_OK, "{}", r.err);
    assert!(r.err.is_empty());
    let lines: Vec<&str> = r.out.lines().collect();
    assert_eq!(lines.len(), tweaks.len() + 1, "summary + one line each");
    assert!(lines[0].starts_with(&format!("{} tweaks:", tweaks.len())), "{}", lines[0]);
    let line = lines.iter().find(|l| l.starts_with(IDS[0])).expect("menu_show_delay is listed");
    assert!(line.contains("not applied"), "{line}");
}

#[test]
fn scan_json_is_an_array_of_ids_and_english_names() {
    let (sbx, tweaks) = sandbox();
    let rows = scan_json(&sbx);
    assert_eq!(rows.len(), tweaks.len());
    for r in &rows {
        for field in ["id", "title", "category", "state", "risk", "expert", "detail"] {
            assert!(r.get(field).is_some(), "{field} in {r}");
        }
        assert!(["applied", "not_applied", "partial", "not_applicable"].contains(&r["state"].as_str().unwrap()), "{r}");
        assert!(["Safe", "Low", "Moderate", "High", "Extreme"].contains(&r["risk"].as_str().unwrap()), "{r}");
        assert!(r["expert"].is_boolean());
    }
    let expert_ids: Vec<&str> = tweaks.iter().filter(|t| t.is_expert()).map(|t| t.id.as_str()).collect();
    assert!(!expert_ids.is_empty(), "the catalog has expert tweaks");
    for r in &rows {
        assert_eq!(r["expert"].as_bool().unwrap(), expert_ids.contains(&r["id"].as_str().unwrap()));
    }
}

#[test]
fn json_output_does_not_depend_on_the_language() {
    let (sbx, _) = sandbox();
    let en = cli_in(Language::English, &sbx, &["scan", "--json"]).out;
    for lang in [Language::German, Language::Japanese, Language::Russian] {
        assert_eq!(cli_in(lang, &sbx, &["scan", "--json"]).out, en, "{lang:?}");
    }
    // The text output is translated.
    let de = cli_in(Language::German, &sbx, &["scan"]).out;
    assert!(de.lines().next().unwrap().contains("Tweaks:"), "{de}");
    assert!(de.contains("nicht angewendet"));
}

#[test]
fn apply_changes_the_system_and_reads_it_back() {
    let (sbx, _) = sandbox();
    assert_eq!(state_of(&sbx, IDS[0]), "not_applied");
    let before = sbx.registry_snapshot();
    let r = cli(&sbx, &["apply", IDS[0]]);
    assert_eq!(r.code, EXIT_OK, "{}", r.err);
    assert!(r.out.contains(&format!("{}: applied", IDS[0])), "{}", r.out);
    assert!(r.out.contains("Applied 1,"), "{}", r.out);
    assert_ne!(sbx.registry_snapshot(), before, "the registry changed");
    assert_eq!(state_of(&sbx, IDS[0]), "applied");

    // The ledger holds the rows, in one batch, each read back as matching.
    let ledger = StateLedger::new(&sbx.default_ledger_path()).unwrap();
    let rows = ledger.get_history().unwrap();
    assert!(!rows.is_empty());
    for row in &rows {
        assert_eq!(row.tweak_id, IDS[0]);
        let meta = ledger.entry_meta(row.id).unwrap().unwrap();
        assert_eq!(meta.readback, Some(Readback::Matches));
        assert!(meta.batch_id.is_some());
    }
    // Again: nothing to do.
    let again = cli(&sbx, &["apply", IDS[0]]);
    assert_eq!(again.code, EXIT_OK, "{}", again.err);
    assert!(again.out.contains("already set"), "{}", again.out);
}

#[test]
fn a_failing_tweak_does_not_stop_the_batch() {
    let (sbx, _) = sandbox();
    // The People button tweak is for Windows 10 only; the sandbox reports Windows 11.
    let r = cli(&sbx, &["apply", IDS[0], IDS[2], IDS[1]]);
    assert_eq!(r.code, EXIT_FAILED, "{}", r.out);
    assert!(r.err.contains(IDS[2]) && r.err.contains("failed"), "the reason is printed: {}", r.err);
    assert!(r.out.contains("Applied 2,") && r.out.contains("not done 1"), "{}", r.out);
    assert_eq!(state_of(&sbx, IDS[0]), "applied");
    assert_eq!(state_of(&sbx, IDS[1]), "applied");
    assert_eq!(state_of(&sbx, IDS[2]), "not_applicable");
}

#[test]
fn an_unknown_id_fails_but_the_others_still_run() {
    let (sbx, _) = sandbox();
    let r = cli(&sbx, &["apply", "no_such_tweak", IDS[0], IDS[0]]);
    assert_eq!(r.code, EXIT_FAILED);
    assert!(r.err.contains("no_such_tweak") && r.err.contains("not in the catalog"), "{}", r.err);
    assert_eq!(state_of(&sbx, IDS[0]), "applied");
    let only_unknown = cli(&sbx, &["apply", "no_such_tweak"]);
    assert_eq!(only_unknown.code, EXIT_FAILED);
}

#[test]
fn dry_run_shows_old_and_new_values_and_changes_nothing() {
    let (sbx, _) = sandbox();
    let before = sbx.registry_snapshot();
    let ledger_path = sbx.default_ledger_path();
    let r = cli(&sbx, &["apply", "--dry-run", IDS[0], IDS[1], IDS[2], "no_such_tweak"]);
    assert_eq!(r.code, EXIT_FAILED, "an unknown id is still reported");
    assert_eq!(sbx.registry_snapshot(), before, "nothing changed");
    assert!(!ledger_path.exists(), "no ledger was created");
    for id in IDS {
        assert!(r.out.contains(id), "{id} listed: {}", r.out);
    }
    assert!(r.out.contains(" -> would set "), "{}", r.out);
    assert!(r.out.contains("registry HKCU\\"), "the target is named: {}", r.out);
    assert!(r.out.contains("not applicable on this PC"), "the Windows 10 tweak says why: {}", r.out);
    assert!(r.out.contains("Dry run: nothing was changed."));
    assert_eq!(state_of(&sbx, IDS[0]), "not_applied");

    // The value the action would set is the catalog's target.
    let tweaks = load_embedded_rules();
    let t = tweaks.iter().find(|t| t.id == IDS[0]).unwrap();
    for action in &t.actions {
        if let winblast0::core::risk::TweakAction::RegistryString { optimized_value, .. } = action {
            assert!(r.out.contains(&format!("would set {optimized_value}")), "{}", r.out);
        }
    }
}

#[test]
fn dry_run_of_an_applied_tweak_says_it_is_already_set() {
    let (sbx, _) = sandbox();
    assert_eq!(cli(&sbx, &["apply", IDS[0]]).code, EXIT_OK);
    let r = cli(&sbx, &["apply", "--dry-run", IDS[0]]);
    assert_eq!(r.code, EXIT_OK);
    assert!(r.out.contains("already at this value"), "{}", r.out);
}

/// Expert tweaks that the sandbox can apply.
fn applicable_expert_ids(sbx: &SandboxEnv, tweaks: &[TweakDefinition]) -> Vec<String> {
    scan_json(sbx)
        .iter()
        .filter(|r| r["expert"] == true && r["state"] == "not_applied")
        .map(|r| r["id"].as_str().unwrap().to_string())
        .filter(|id| tweaks.iter().any(|t| &t.id == id))
        .collect()
}

#[test]
fn expert_tweaks_are_refused_without_the_expert_flag() {
    let (sbx, tweaks) = sandbox();
    let experts = applicable_expert_ids(&sbx, &tweaks);
    assert!(!experts.is_empty());
    let before = sbx.registry_snapshot();
    let id = experts[0].as_str();
    let r = cli(&sbx, &["apply", id]);
    assert_eq!(r.code, EXIT_FAILED);
    assert!(r.err.contains(id) && r.err.contains("--expert"), "{}", r.err);
    assert_eq!(sbx.registry_snapshot(), before, "nothing changed");
    assert!(!sbx.default_ledger_path().exists() || StateLedger::new(&sbx.default_ledger_path()).unwrap().count_history().unwrap() == 0);
    // Also refused in a dry run, next to a normal tweak that is still previewed.
    let dry = cli(&sbx, &["apply", "--dry-run", id, IDS[0]]);
    assert_eq!(dry.code, EXIT_FAILED);
    assert!(dry.err.contains("--expert") && dry.out.contains(IDS[0]) && !dry.out.contains(id), "{} / {}", dry.out, dry.err);
}

#[test]
fn expert_tweaks_apply_with_the_expert_flag() {
    let (sbx, tweaks) = sandbox();
    let mut applied_one = false;
    for id in applicable_expert_ids(&sbx, &tweaks) {
        let r = cli(&sbx, &["apply", "--expert", &id]);
        if r.code == EXIT_OK {
            assert_eq!(state_of(&sbx, &id), "applied", "{id}");
            applied_one = true;
            break;
        }
        assert!(!r.err.contains("--expert"), "{id} is not refused with the flag: {}", r.err);
    }
    assert!(applied_one, "at least one expert tweak applies in the sandbox");
}

#[test]
fn undo_restores_the_registry_byte_for_byte() {
    let (sbx, _) = sandbox();
    let before = sbx.registry_snapshot();
    assert_eq!(cli(&sbx, &["apply", IDS[0], IDS[1]]).code, EXIT_OK);
    let applied = sbx.registry_snapshot();
    assert_ne!(applied, before);

    // A dry run lists what would be restored and changes nothing.
    let dry = cli(&sbx, &["undo", "--dry-run", IDS[0], IDS[1]]);
    assert_eq!(dry.code, EXIT_OK, "{}", dry.err);
    assert!(dry.out.contains("would restore") && dry.out.contains("entry "), "{}", dry.out);
    assert_eq!(sbx.registry_snapshot(), applied);

    let r = cli(&sbx, &["undo", IDS[0], IDS[1]]);
    assert_eq!(r.code, EXIT_OK, "{}{}", r.out, r.err);
    assert!(r.out.contains("Undone 2,"), "{}", r.out);
    assert_eq!(sbx.registry_snapshot(), before, "exactly the values from before");
    assert_eq!(state_of(&sbx, IDS[0]), "not_applied");

    // Nothing is left to undo.
    let again = cli(&sbx, &["undo", IDS[0]]);
    assert_eq!(again.code, EXIT_OK);
    assert!(again.out.contains("nothing recorded to undo"), "{}", again.out);
}

#[test]
fn undo_all_takes_back_every_recorded_change() {
    let (sbx, _) = sandbox();
    let empty = cli(&sbx, &["undo", "--all"]);
    assert_eq!(empty.code, EXIT_OK);
    assert!(empty.out.contains("nothing to undo"), "{}", empty.out);

    let before = sbx.registry_snapshot();
    assert_eq!(cli(&sbx, &["apply", IDS[0]]).code, EXIT_OK);
    assert_eq!(cli(&sbx, &["apply", IDS[1]]).code, EXIT_OK);
    let dry = cli(&sbx, &["undo", "--all", "--dry-run"]);
    assert_eq!(dry.code, EXIT_OK);
    assert!(dry.out.contains(IDS[0]) && dry.out.contains(IDS[1]));
    assert_ne!(sbx.registry_snapshot(), before);

    let r = cli(&sbx, &["undo", "--all"]);
    assert_eq!(r.code, EXIT_OK, "{}{}", r.out, r.err);
    assert_eq!(sbx.registry_snapshot(), before);
}

#[test]
fn undo_of_an_unknown_id_fails() {
    let (sbx, _) = sandbox();
    let r = cli(&sbx, &["undo", "no_such_tweak"]);
    assert_eq!(r.code, EXIT_FAILED);
    assert!(r.err.contains("no_such_tweak"), "{}", r.err);
}

#[test]
fn export_holds_the_scan_and_the_history_with_the_2_0_facts() {
    let (sbx, tweaks) = sandbox();
    // No ledger yet: an empty history, and the export does not create one.
    let first = cli(&sbx, &["export", "--json"]);
    assert_eq!(first.code, EXIT_OK, "{}", first.err);
    let doc: Value = serde_json::from_str(&first.out).unwrap();
    assert_eq!(doc["scan"].as_array().unwrap().len(), tweaks.len());
    assert!(doc["history"].as_array().unwrap().is_empty());
    assert!(!sbx.default_ledger_path().exists());

    assert_eq!(cli(&sbx, &["apply", IDS[0]]).code, EXIT_OK);
    let file = sbx.default_ledger_path().with_file_name("export.json");
    let r = cli(&sbx, &["export", "--json", file.to_str().unwrap()]);
    assert_eq!(r.code, EXIT_OK, "{}", r.err);
    assert!(r.out.contains("export.json"));
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(doc["program_version"], env!("CARGO_PKG_VERSION"));
    assert!(doc["catalog_version"].as_str().is_some_and(|v| !v.is_empty()));
    let history = doc["history"].as_array().unwrap();
    assert!(!history.is_empty());
    for row in history {
        assert_eq!(row["tweak_id"], IDS[0]);
        assert_eq!(row["rolled_back"], false);
        assert_eq!(row["readback"], "matches");
        assert!(row["batch_id"].as_str().is_some());
        assert!(row["catalog_version"].as_str().is_some());
        assert!(row["windows_build"].as_u64().is_some());
        for field in ["id", "action", "original_value", "new_value", "timestamp", "reversible"] {
            assert!(row.get(field).is_some(), "{field}");
        }
    }
    let ids: Vec<i64> = history.iter().map(|r| r["id"].as_i64().unwrap()).collect();
    assert!(ids.windows(2).all(|w| w[0] < w[1]), "oldest first");

    // A file that cannot be written is a failure, not a crash.
    let bad = sbx.default_ledger_path().with_file_name("no_such_dir").join("x.json");
    let r = cli(&sbx, &["export", "--json", bad.to_str().unwrap()]);
    assert_eq!(r.code, EXIT_FAILED);
    assert!(r.err.contains("Could not write"), "{}", r.err);
}

#[test]
fn help_and_usage_errors() {
    let (sbx, _) = sandbox();
    for args in [&["help"][..], &["--help"], &["apply", "--help"], &["scan", "-h"]] {
        let r = cli(&sbx, args);
        assert_eq!(r.code, EXIT_OK, "{args:?}");
        assert!(r.out.starts_with("Usage: winblast0 cli"), "{args:?}: {}", r.out);
        assert!(r.err.is_empty());
    }
    let wrong: [&[&str]; 11] = [
        &[],
        &["frobnicate"],
        &["apply"],
        &["apply", "--bogus", IDS[0]],
        &["apply", "--all", IDS[0]],
        &["undo"],
        &["undo", "--all", IDS[0]],
        &["undo", "--bogus"],
        &["export"],
        &["scan", "extra"],
        &["export", "--json", "a.json", "b.json"],
    ];
    let before = sbx.registry_snapshot();
    for args in wrong {
        let r = cli(&sbx, args);
        assert_eq!(r.code, EXIT_USAGE, "{args:?}: {}{}", r.out, r.err);
        assert!(r.err.contains("Usage: winblast0 cli"), "{args:?}: the usage text goes to the error stream");
        assert!(r.out.is_empty(), "{args:?}");
    }
    assert_eq!(sbx.registry_snapshot(), before);
    assert!(cli(&sbx, &["frobnicate"]).err.contains("Unknown command: frobnicate"));
}

#[test]
fn commands_that_change_windows_need_administrator_rights() {
    let (sbx, _) = sandbox();
    // Applied while elevated, so there is something to undo.
    assert_eq!(cli(&sbx, &["apply", IDS[0]]).code, EXIT_OK);
    sbx.state_write().elevated = false;
    let before = sbx.registry_snapshot();

    for args in [&["apply", IDS[1]][..], &["undo", IDS[0]], &["undo", "--all"]] {
        let r = cli(&sbx, args);
        assert_eq!(r.code, EXIT_NEEDS_ADMIN, "{args:?}");
        assert!(r.err.contains("administrator terminal"), "{}", r.err);
        assert!(r.out.is_empty());
    }
    assert_eq!(sbx.registry_snapshot(), before, "nothing changed");

    // Reading is fine without administrator rights.
    for args in [&["scan"][..], &["scan", "--json"], &["export", "--json"], &["apply", "--dry-run", IDS[1]], &["undo", "--dry-run", IDS[0]]] {
        assert_eq!(cli(&sbx, args).code, EXIT_OK, "{args:?}");
    }
    assert_eq!(sbx.registry_snapshot(), before);
}

#[test]
fn the_texts_are_in_every_language_and_every_key_the_code_uses_exists() {
    use winblast0::core::extra_i18n::tr_extra;
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/cli.rs")).unwrap();
    let mut keys = std::collections::BTreeSet::new();
    let mut rest = src.as_str();
    while let Some(at) = rest.find("\"Cli") {
        let tail = &rest[at + 1..];
        let end = tail.find('"').unwrap();
        keys.insert(tail[..end].to_string());
        rest = &tail[end..];
    }
    // The risk keys are built from the risk name.
    for r in ["Safe", "Low", "Moderate", "High", "Extreme"] {
        keys.insert(format!("CliRisk{r}"));
    }
    keys.retain(|k| k.chars().all(|c| c.is_ascii_alphanumeric()));
    assert!(keys.len() > 40, "{keys:?}");
    for key in &keys {
        for lang in Language::ALL {
            let t = tr_extra(lang, key).unwrap_or_else(|| panic!("{key} missing for {lang:?}"));
            assert!(!t.trim().is_empty());
        }
    }
    // The other way: every text of the language files named Cli... is used by the code.
    let en = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/i18n/en.toml")).unwrap();
    for line in en.lines().filter(|l| l.starts_with("Cli")) {
        let key = line.split(" = ").next().unwrap();
        assert!(keys.contains(key), "{key} is not used by src/cli.rs");
    }
}
