//! Catalog 2.0 (`assets/catalog`): every file parses strictly, the move from the 1.x files
//! (`tests/fixtures/catalog_1x`) changed no value, and the source and test records are visible.

use std::path::Path;

use serde_json::Value;
use winblast0::core::catalog::{self, parse, EMBEDDED};
use winblast0::core::i18n::Language;
use winblast0::core::risk::{SecurityImpact, TweakCatalog};
use winblast0::core::wintune_catalog::parse_catalog;

/// The 1.x files in the order the 1.x loaders read them.
const RULES_1X: [&str; 12] = [
    "bloatware_appx", "hardware_tuning", "os_settings", "privacy", "registry_lag", "telemetry_apps",
    "telemetry_os", "ai_privacy_ext", "perf_power_ext", "ux_customization", "system_deep_opt",
    "gaming_latency_ultra",
];
/// Tweaks that are new in 2.0 and so have no 1.x entry to be compared with.
const NEW_IN_2_0: [&str; 1] = ["nvidia_prefer_contiguous_system_memory"];
const WINTUNE_1X: [&str; 7] = ["update", "power", "privacy", "notify", "sound", "gaming", "members"];

fn fixture(dir: &str, name: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/catalog_1x").join(dir).join(format!("{name}.toml"));
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// Paths below `path` where `a` and `b` differ.
fn diff(path: &str, a: &Value, b: &Value, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                diff(&format!("{path}.{k}"), x.get(k).unwrap_or(&Value::Null), y.get(k).unwrap_or(&Value::Null), out);
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                diff(&format!("{path}[{i}]"), p, q, out);
            }
        }
        _ if a != b => out.push(format!("{path}: 1.x {a} / 2.0 {b}")),
        _ => {}
    }
}

#[test]
fn every_catalog_file_parses_and_is_built_in() {
    let c = parse(EMBEDDED).unwrap_or_else(|errors| {
        let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();
        panic!("catalog rejected:\n{}", lines.join("\n"))
    });
    assert_eq!((c.tweaks.len(), c.settings.len()), (216, 176));
    assert_eq!(catalog::embedded().tweaks.len(), c.tweaks.len(), "the built-in catalog loads");
    let mut on_disk: Vec<String> = std::fs::read_dir("assets/catalog")
        .expect("assets/catalog")
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    on_disk.sort();
    let mut built_in: Vec<String> = EMBEDDED.iter().map(|(n, _)| n.to_string()).collect();
    built_in.sort();
    assert_eq!(on_disk, built_in, "every file in assets/catalog is compiled in, and only those");
    for (name, text) in EMBEDDED {
        let disk = std::fs::read_to_string(Path::new("assets/catalog").join(name)).unwrap();
        assert_eq!(&disk, text, "{name}: the built-in copy is the file");
    }
    assert!(!Path::new("assets/rules").exists() && !Path::new("assets/wintune").exists(), "1.x folders are gone");
}

#[test]
fn catalog_2_holds_the_same_values_as_the_1x_files() {
    let c = parse(EMBEDDED).expect("catalog");

    let mut old_tweaks = Vec::new();
    for name in RULES_1X {
        let file: TweakCatalog = toml::from_str(&fixture("rules", name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        old_tweaks.extend(file.tweaks);
    }
    let old_ids: Vec<&str> = old_tweaks.iter().map(|t| t.id.as_str()).collect();
    let (added, moved): (Vec<_>, Vec<_>) = c.tweaks.iter().partition(|t| NEW_IN_2_0.contains(&t.id.as_str()));
    assert_eq!(added.len(), NEW_IN_2_0.len(), "every new tweak is in the catalog");
    let new_ids: Vec<&str> = moved.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(old_ids, new_ids, "same tweaks in the same order");
    let mut problems = Vec::new();
    for (old, new) in old_tweaks.iter().zip(moved) {
        diff(&old.id, &serde_json::to_value(old).unwrap(), &serde_json::to_value(new).unwrap(), &mut problems);
    }

    let texts: Vec<String> = WINTUNE_1X.iter().map(|n| fixture("wintune", n)).collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let old_settings = parse_catalog(&refs).expect("1.x settings");
    let old_ids: Vec<&str> = old_settings.iter().map(|s| s.id.as_str()).collect();
    let new_ids: Vec<&str> = c.settings.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(old_ids, new_ids, "same settings in the same order");
    for (old, new) in old_settings.iter().zip(&c.settings) {
        if old != new {
            let before = problems.len();
            diff(&old.id, &serde_json::to_value(old).unwrap(), &serde_json::to_value(new).unwrap(), &mut problems);
            if problems.len() == before {
                problems.push(format!("{}: differs", old.id));
            }
        }
    }
    assert!(problems.is_empty(), "catalog 2.0 changed values:\n{}", problems.join("\n"));
    println!("{} tweaks and {} settings equal to the 1.x files", old_tweaks.len(), c.settings.len());
}

#[test]
fn source_coverage_is_counted_and_sources_exist() {
    let c = parse(EMBEDDED).expect("catalog");
    let missing = |ids: Vec<&str>| ids.into_iter().filter(|id| c.facts[*id].source.is_empty()).count();
    let tweaks: Vec<&str> = c.tweaks.iter().map(|t| t.id.as_str()).collect();
    let settings: Vec<&str> = c.settings.iter().map(|s| s.id.as_str()).collect();
    let (nt, ns) = (tweaks.len(), settings.len());
    let (mt, ms) = (missing(tweaks), missing(settings));
    println!("catalog source coverage: tweaks {}/{nt} have a source ({mt} without), settings {}/{ns} ({ms} without)", nt - mt, ns - ms);
    let tested = c.facts.values().filter(|f| !f.tested_on.is_empty()).count();
    println!("catalog entries with a recorded real-Windows test: {tested}");
    for f in c.facts.values() {
        for s in f.source.iter().filter(|s| s.starts_with("docs/")) {
            assert!(Path::new(s).is_file(), "source {s} does not exist");
        }
    }
}

#[test]
fn security_ratings_match_for_tweaks_and_settings() {
    let c = parse(EMBEDDED).expect("catalog");
    let weak_settings: Vec<&str> =
        c.settings.iter().filter(|s| s.security() == SecurityImpact::Weakens).map(|s| s.id.as_str()).collect();
    for id in ["uac_level", "app_source", "ps_policy_machine"] {
        assert!(weak_settings.contains(&id), "{id} weakens a protection: {weak_settings:?}");
    }
    assert_eq!(c.tweaks.iter().filter(|t| t.is_expert()).count(), 9);
}

#[test]
fn a_broken_real_file_is_rejected_with_its_file_and_line() {
    let (name, text) = EMBEDDED.iter().find(|(n, _)| *n == "privacy.toml").unwrap();
    // the third entry gets a misspelled field
    let third = text.match_indices("[[entry]]").nth(2).unwrap().0;
    let id_line = text[..third].matches('\n').count() + 2;
    let at = third + text[third..].find("title = ").unwrap();
    let bad = format!("{}titel = \"x\"\r\n{}", &text[..at], &text[at..]);
    let e = parse(&[(name, &bad)]).expect_err("unknown field");
    assert_eq!(e.len(), 1, "{e:?}");
    assert_eq!(e[0].file, "privacy.toml");
    assert!(e[0].line >= id_line && e[0].line <= id_line + 6, "line {} near {id_line}: {}", e[0].line, e[0]);
    assert!(e[0].message.contains("titel"), "{}", e[0]);

    let cut = format!("{}\r\n[[entry]]\r\nid = ", text);
    let e = parse(&[(name, &cut)]).expect_err("syntax error");
    assert!(e[0].line >= text.lines().count(), "{}", e[0]);
}

#[test]
fn the_window_says_when_an_entry_was_not_tested_on_real_windows() {
    // Windows 11 only, so the Windows 10 VM could not run it.
    assert_eq!(catalog::tested_text(Language::English, "notepad_ai"), "Not tested on a real Windows yet");
    assert_ne!(catalog::tested_text(Language::German, "notepad_ai"), "Not tested on a real Windows yet");
    // Applied, read back and undone in the recorded VM run of 2026-12-24 (CHANGELOG.md).
    assert_eq!(catalog::tested_text(Language::English, "menu_show_delay"), "Tested on Windows builds: 19044");
    assert_eq!(catalog::tested_text(Language::English, "uac_level"), "Tested on Windows builds: 19044");
    for (id, facts) in &parse(EMBEDDED).expect("catalog").facts {
        let says_untested = catalog::tested_text(Language::English, id) == "Not tested on a real Windows yet";
        assert_eq!(says_untested, facts.tested_on.is_empty(), "{id}");
    }
}
