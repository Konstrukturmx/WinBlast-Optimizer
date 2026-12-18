//! The language files (`assets/i18n/<code>.toml`): every key that a language lacks, and every
//! key no code knows (stale), is listed and fails the test.

use std::collections::{BTreeSet, HashSet};

use strum::VariantArray;
use winblast0::core::i18n::{Language, TextKey};
use winblast0::core::lang_files::{self, SECTIONS};
use winblast0::core::tweak_i18n::RETIRED_TWEAK_IDS;
use winblast0::core::view_i18n::ViewTextKey;

/// Sections whose English text is not in `en.toml` (tweak texts are in assets/catalog, app, feature
/// and service names come from their lists or from Windows). Every other language must have what
/// any of them has.
const NO_ENGLISH: &[&str] = &[
    "tweak_title",
    "tweak_desc",
    "tweak_broken",
    "winget_category",
    "winget_desc",
    "feature_name",
    "feature_desc",
    "telemetry_service",
];

/// Sections whose keys the code names as literals in these files.
const LITERAL_KEYS: &[(&str, &str)] = &[
    ("status", "crates/winblast-core/src/status_i18n.rs"),
    ("scan_detail", "crates/winblast-core/src/status_i18n.rs"),
    ("service_start_mode", "crates/winblast-core/src/status_i18n.rs"),
    ("feature_state", "crates/winblast-core/src/status_i18n.rs"),
    ("task_state", "crates/winblast-core/src/status_i18n.rs"),
    ("ledger_action", "crates/winblast-core/src/status_i18n.rs"),
    ("error_prefix", "crates/winblast-core/src/status_i18n.rs"),
    ("error_text", "crates/winblast-core/src/status_i18n.rs"),
];

fn non_english() -> impl Iterator<Item = Language> {
    Language::ALL.into_iter().skip(1)
}

fn keys(lang: Language, section: &str) -> BTreeSet<&'static str> {
    lang_files::file(lang).keys(section).collect()
}

fn catalog_ids() -> HashSet<String> {
    winblast0::core::risk::load_embedded_rules().into_iter().map(|t| t.id).collect()
}

fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// All Rust sources of the program and its core crate in one string (for keys the code names as
/// literals), plus the core tests that moved out of the core crate in 2.0.
fn sources() -> String {
    let mut out = std::fs::read_to_string(root().join("tests/core_cross_layer.rs")).unwrap();
    let mut stack = vec![root().join("src"), root().join("crates/winblast-core/src")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push_str(&std::fs::read_to_string(&p).unwrap());
            }
        }
    }
    out
}

#[test]
fn every_language_file_parses_and_has_only_known_sections() {
    for lang in Language::ALL {
        let f = lang_files::parse(lang_files::source(lang))
            .unwrap_or_else(|e| panic!("assets/i18n/{}.toml: {e}", lang.code()));
        for s in f.sections() {
            assert!(SECTIONS.contains(&s), "{}.toml: unknown section [{s}]", lang.code());
        }
    }
}

/// Lists every key a language file lacks.
#[test]
fn no_language_misses_a_key() {
    let mut missing = Vec::new();
    for &section in SECTIONS {
        let reference: BTreeSet<&str> = if NO_ENGLISH.contains(&section) {
            non_english().flat_map(|l| keys(l, section)).collect()
        } else {
            keys(Language::English, section)
        };
        for lang in non_english() {
            let have = keys(lang, section);
            for k in reference.difference(&have) {
                missing.push(format!("{}.toml [{section}] {k}", lang.code()));
            }
        }
    }
    // Code-side references: enums, catalog tweaks, curated lists.
    for k in TextKey::VARIANTS {
        let name: &str = k.into();
        if !keys(Language::English, "ui").contains(name) {
            missing.push(format!("en.toml [ui] {name}"));
        }
    }
    for k in &ViewTextKey::VARIANTS[..ViewTextKey::TOTAL_KEYS] {
        let name: &str = k.into();
        if !keys(Language::English, "view").contains(name) {
            missing.push(format!("en.toml [view] {name}"));
        }
    }
    let rules = winblast0::core::risk::load_embedded_rules();
    for lang in non_english() {
        for t in &rules {
            for section in ["tweak_title", "tweak_desc"] {
                if lang_files::own(lang, section, &t.id).is_none() {
                    missing.push(format!("{}.toml [{section}] {}", lang.code(), t.id));
                }
            }
            if !t.valuation.broken_features.is_empty() && lang_files::own_list(lang, "tweak_broken", &t.id).is_none() {
                missing.push(format!("{}.toml [tweak_broken] {}", lang.code(), t.id));
            }
        }
        for a in winblast0::tools::features_apps::CURATED_WINGET_APPS {
            for section in ["winget_category", "winget_desc"] {
                if lang_files::own(lang, section, a.id).is_none() {
                    missing.push(format!("{}.toml [{section}] {}", lang.code(), a.id));
                }
            }
        }
        for (svc, _) in winblast0::scanner::telemetry_scanner::KNOWN_TELEMETRY_SERVICES {
            if lang_files::own(lang, "telemetry_service", svc).is_none() {
                missing.push(format!("{}.toml [telemetry_service] {svc}", lang.code()));
            }
        }
    }
    assert!(missing.is_empty(), "{} missing texts:\n{}", missing.len(), missing.join("\n"));
}

/// Lists every key no code knows.
#[test]
fn no_language_file_has_a_stale_key() {
    let src = sources();
    let catalog = catalog_ids();
    let tweak_known = |id: &str| catalog.contains(id) || RETIRED_TWEAK_IDS.contains(&id);
    let winget: HashSet<&str> =
        winblast0::tools::features_apps::CURATED_WINGET_APPS.iter().map(|a| a.id).collect();
    let features: HashSet<String> = winblast0::tools::features_apps::curated_windows_features_meta()
        .into_iter()
        .map(|f| f.0.split("~~~~").next().unwrap_or(f.0).split("~~~").next().unwrap_or(f.0).to_string())
        .collect();
    let services: HashSet<&str> =
        winblast0::scanner::telemetry_scanner::KNOWN_TELEMETRY_SERVICES.iter().map(|s| s.0).collect();
    let ui: HashSet<&str> = TextKey::VARIANTS.iter().map(|k| k.into()).collect();
    let view: HashSet<&str> = ViewTextKey::VARIANTS[..ViewTextKey::TOTAL_KEYS].iter().map(|k| k.into()).collect();
    let mut stale = Vec::new();
    for lang in Language::ALL {
        for &section in SECTIONS {
            for k in keys(lang, section) {
                let known = match section {
                    "ui" => ui.contains(k),
                    "view" => view.contains(k),
                    "tweak_title" | "tweak_desc" | "tweak_broken" => tweak_known(k),
                    "winget_category" | "winget_desc" => winget.contains(k),
                    "feature_name" | "feature_desc" => features.contains(k),
                    "telemetry_service" => services.contains(k) || src.contains(&format!("\"{k}\"")),
                    "explain" => winblast0::core::tweak_explain::get(k).is_some(),
                    _ if lang != Language::English => keys(Language::English, section).contains(k),
                    _ => match LITERAL_KEYS.iter().find(|(s, _)| *s == section) {
                        Some((_, file)) => std::fs::read_to_string(root().join(file))
                            .unwrap()
                            .contains(&format!("\"{}\"", k.replace('\\', "\\\\").replace('"', "\\\""))),
                        // [extra] keys are also built at run time; categories, power plans,
                        // ledger tokens and Windows settings are defined by en.toml (settings
                        // are checked against the catalog in wintune_i18n).
                        None => true,
                    },
                };
                if !known {
                    stale.push(format!("{}.toml [{section}] {k}", lang.code()));
                }
            }
        }
    }
    assert!(stale.is_empty(), "{} stale texts:\n{}", stale.len(), stale.join("\n"));
}

/// English is the fallback for a key a language lacks.
#[test]
fn english_is_the_fallback() {
    let en = lang_files::own(Language::English, "ui", "AppTitle");
    assert!(en.is_some());
    for lang in Language::ALL {
        assert!(lang_files::text(lang, "ui", "AppTitle").is_some());
        assert_eq!(lang_files::text(lang, "ui", "NoSuchKey"), None);
    }
}
