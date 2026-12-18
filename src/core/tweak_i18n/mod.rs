//! Tweak texts and the names of categories, WinGet apps, Windows optional features, telemetry
//! services, power schemes and ledger value tokens in all 8 languages. The texts are in the
//! language files (`assets/i18n/<code>.toml`, see [`crate::core::lang_files`]).

use crate::core::i18n::Language;
use crate::core::lang_files;

/// Localized display text for a catalog [`crate::core::risk::TweakDefinition`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalizedTweakText {
    pub title: &'static str,
    pub description: &'static str,
    pub broken_features: &'static [&'static str],
}

/// Tweaks taken out of the catalog. Their texts stay in the language files because the undo
/// history still names them.
pub const RETIRED_TWEAK_IDS: &[&str] = &[
    // Retired in 1.9.2: the same value as increase_gpu_tdr_timeout.
    "gpu_shader_cache_size",
    "disable_page_file_encryption",
    "enable_hardware_task_offload",
    "enable_large_ntfs_frs",
    // Retired in 2.0: no effect on current Windows, or an exact copy of another tweak.
    "optimize_tcp_syn_attack_protection",
    "large_system_cache",
    "optimize_disk_io_page_lock_limit",
    "increase_nonpaged_pool_quota",
    "disable_memory_compression",
    "disable_hpet_synthetic_timer",
    "disable_dwm_composition_throttle",
    "mouse_data_queue_size",
    "enable_windowed_game_optimizations",
    "disable_game_bar_presence_writer",
    "gamedvr_config_store",
    "spotlight_features_disable",
];

/// Language-file sections of this module.
pub const TITLE: &str = "tweak_title";
pub const DESCRIPTION: &str = "tweak_desc";
pub const BROKEN: &str = "tweak_broken";
const CATEGORY: &str = "category";
const SUB_CATEGORY: &str = "sub_category";
const WINGET_CATEGORY: &str = "winget_category";
const WINGET_DESC: &str = "winget_desc";
const FEATURE_NAME: &str = "feature_name";
const FEATURE_DESC: &str = "feature_desc";
const TELEMETRY_SERVICE: &str = "telemetry_service";
const POWER_SCHEME: &str = "power_scheme";
const LEDGER_TOKEN: &str = "ledger_token";

/// The key of `section` in `lang`'s file that equals `raw` ignoring ASCII case and outer spaces.
fn find_key(lang: Language, section: &str, raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim();
    lang_files::file(lang).keys(section).find(|k| k.eq_ignore_ascii_case(trimmed))
}

/// Translation of a name whose English form is the key; any other name, and English, stay as
/// they are.
fn lookup_text<'a>(lang: Language, raw: &'a str, section: &str) -> &'a str {
    if lang == Language::English {
        return raw;
    }
    find_key(lang, section, raw)
        .and_then(|k| lang_files::own(lang, section, k))
        .unwrap_or(raw)
}

/// A (name, description) pair kept in two sections under the same key; `None` for English.
fn lookup_pair(
    lang: Language,
    raw: &str,
    first: &str,
    second: &str,
) -> Option<(&'static str, &'static str)> {
    if lang == Language::English {
        return None;
    }
    let key = find_key(lang, first, raw)?;
    Some((lang_files::own(lang, first, key)?, lang_files::own(lang, second, key)?))
}

fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.len() > h.len() {
        return false;
    }
    h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

/// Look up localized title, description, and `broken_features` for a catalog tweak ID.
///
/// Returns `None` for [`Language::English`] so callers can use the canonical TOML strings directly.
pub fn localize_tweak(lang: Language, tweak_id: &str) -> Option<LocalizedTweakText> {
    if lang == Language::English {
        return None;
    }
    Some(LocalizedTweakText {
        title: lang_files::own(lang, TITLE, tweak_id)?,
        description: lang_files::own(lang, DESCRIPTION, tweak_id)?,
        broken_features: lang_files::own_list(lang, BROKEN, tweak_id).unwrap_or(&[]),
    })
}

/// English tweak title kept in `en.toml` for tweaks that are asked for by id. Tweaks that were
/// taken out of the catalog stay there and in the language files: the undo history still names them.
pub fn tweak_title(id: &str) -> Option<&'static str> {
    lang_files::own(Language::English, TITLE, id)
}

/// English tweak description kept in `en.toml` (see [`tweak_title`]).
pub fn tweak_description(id: &str) -> Option<&'static str> {
    lang_files::own(Language::English, DESCRIPTION, id)
}

/// Localize a raw catalog category name across all 8 languages, falling back to `raw_category`.
pub fn localize_category(lang: Language, raw_category: &str) -> &str {
    lookup_text(lang, raw_category, CATEGORY)
}

/// Localize a tweak sub-category badge across all 8 languages, falling back to `raw_sub`.
pub fn localize_sub_category(lang: Language, raw_sub: &str) -> &str {
    lookup_text(lang, raw_sub, SUB_CATEGORY)
}

/// Canonical check indicating whether a raw catalog category belongs to Privacy or Telemetry.
pub fn is_privacy_or_telemetry_category(raw_category: &str) -> bool {
    contains_ascii_ci(raw_category, "privacy") || contains_ascii_ci(raw_category, "telemetry")
}

/// Return localized `(category, description)` for a curated WinGet package ID.
///
/// Returns `None` for [`Language::English`] or unknown IDs.
pub fn localize_winget(lang: Language, app_id: &str) -> Option<(&'static str, &'static str)> {
    lookup_pair(lang, app_id, WINGET_CATEGORY, WINGET_DESC)
}

/// Return localized `(display_name, description)` for a curated Windows optional
/// feature or capability (matching exact keys or base prefixes before `~~~~`/`~~~`).
///
/// Returns `None` for [`Language::English`] or unknown features.
pub fn localize_optional_feature(
    lang: Language,
    feature_name: &str,
) -> Option<(&'static str, &'static str)> {
    let base = feature_name
        .trim()
        .split("~~~~")
        .next()
        .unwrap_or(feature_name)
        .split("~~~")
        .next()
        .unwrap_or(feature_name);
    lookup_pair(lang, base, FEATURE_NAME, FEATURE_DESC)
}

/// Return localized human-readable description for a known telemetry service name.
///
/// Returns `None` for [`Language::English`] or unknown service names.
pub fn localize_telemetry_service(lang: Language, service_name: &str) -> Option<&'static str> {
    if lang == Language::English {
        return None;
    }
    let key = find_key(lang, TELEMETRY_SERVICE, service_name)?;
    lang_files::own(lang, TELEMETRY_SERVICE, key)
}

/// Localize canonical Windows and WinBlast0 power scheme names case-insensitively across all 8 languages.
pub fn localize_power_scheme_name(lang: Language, raw_name: &str) -> &str {
    lookup_text(lang, raw_name, POWER_SCHEME)
}

/// Translate common SQLite ledger value tokens across all 8 languages while preserving
/// numeric, hex, or custom values verbatim.
pub fn localize_ledger_token(lang: Language, token: &str) -> String {
    match find_key(Language::English, LEDGER_TOKEN, token) {
        Some(key) => lang_files::text(lang, LEDGER_TOKEN, key).unwrap_or(key).to_string(),
        None => token.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::risk::load_embedded_rules;
    use crate::scanner::telemetry_scanner::KNOWN_TELEMETRY_SERVICES;
    use crate::tools::features_apps::{curated_windows_features_meta, CURATED_WINGET_APPS};

    const NON_ENGLISH_LANGS: [Language; 7] = [
        Language::Turkish,
        Language::German,
        Language::French,
        Language::Spanish,
        Language::Russian,
        Language::Chinese,
        Language::Japanese,
    ];

    #[test]
    fn test_all_tweaks_localized_all_7_languages() {
        let tweaks = load_embedded_rules();
        assert_eq!(tweaks.len(), 214, "Expected 214 embedded catalog tweaks");

        for tweak in &tweaks {
            assert!(
                localize_tweak(Language::English, &tweak.id).is_none(),
                "English should return None for {}",
                tweak.id
            );

            for lang in NON_ENGLISH_LANGS {
                let loc = localize_tweak(lang, &tweak.id).unwrap_or_else(|| {
                    panic!(
                        "Missing localization for tweak '{}' in {:?}",
                        tweak.id, lang
                    )
                });
                assert!(
                    !loc.title.trim().is_empty(),
                    "Empty localized title for '{}' in {:?}",
                    tweak.id,
                    lang
                );
                assert!(
                    !loc.description.trim().is_empty(),
                    "Empty localized description for '{}' in {:?}",
                    tweak.id,
                    lang
                );
                assert_eq!(
                    loc.broken_features.len(),
                    tweak.valuation.broken_features.len(),
                    "broken_features count mismatch for '{}' in {:?}",
                    tweak.id,
                    lang
                );
                for bf in loc.broken_features {
                    assert!(
                        !bf.trim().is_empty(),
                        "Empty broken_features entry for '{}' in {:?}",
                        tweak.id,
                        lang
                    );
                }
            }
        }
    }

    #[test]
    fn test_categories_and_sub_categories() {
        let categories = [
            "Bloatware",
            "GPU Tuning",
            "Hardware Tuning",
            "OS Settings",
            "Privacy",
            "Registry Lag",
            "Telemetry (Apps)",
            "Telemetry (OS)",
            "Kernel & Memory Optimization",
            "Network Stack Optimization",
            "GPU & Display Pipeline",
            "Storage & IO Optimization",
            "Scheduler & Latency",
        ];
        let sub_categories = [
            "Power",
            "Performance",
            "Power & Clocks",
            "Latency",
            "Compositor",
            "Driver & Clarity",
            "Diagnostics",
        ];

        for lang in Language::ALL {
            for cat in categories {
                let loc = localize_category(lang, cat);
                assert!(!loc.trim().is_empty());
                if lang == Language::English {
                    assert_eq!(loc, cat);
                } else {
                    assert_ne!(loc, cat, "Category '{}' untranslated for {:?}", cat, lang);
                }
            }
            assert_eq!(
                localize_category(lang, "Custom Category"),
                "Custom Category"
            );

            for sub in sub_categories {
                let loc = localize_sub_category(lang, sub);
                assert!(!loc.trim().is_empty());
                if lang == Language::English {
                    assert_eq!(loc, sub);
                }
            }
            assert_eq!(localize_sub_category(lang, "Custom Sub"), "Custom Sub");
        }

        assert!(is_privacy_or_telemetry_category("Privacy"));
        assert!(is_privacy_or_telemetry_category("Telemetry (OS)"));
        assert!(is_privacy_or_telemetry_category("Telemetry (Apps)"));
        assert!(!is_privacy_or_telemetry_category("Bloatware"));
        assert!(!is_privacy_or_telemetry_category("GPU Tuning"));
        assert!(!is_privacy_or_telemetry_category("Hardware Tuning"));
        assert!(!is_privacy_or_telemetry_category("OS Settings"));
        assert!(!is_privacy_or_telemetry_category("Registry Lag"));
    }

    #[test]
    fn test_winget_optional_features_and_telemetry_services() {
        assert_eq!(CURATED_WINGET_APPS.len(), 12);
        for app in CURATED_WINGET_APPS {
            assert!(localize_winget(Language::English, app.id).is_none());
            for lang in NON_ENGLISH_LANGS {
                let (cat, desc) = localize_winget(lang, app.id).unwrap_or_else(|| {
                    panic!("Missing WinGet localization for '{}' in {:?}", app.id, lang)
                });
                assert!(!cat.trim().is_empty());
                assert!(!desc.trim().is_empty());
            }
        }

        let feats = curated_windows_features_meta();
        assert_eq!(feats.len(), 10);
        for (name, _, _, _, _) in &feats {
            assert!(localize_optional_feature(Language::English, name).is_none());
            for lang in NON_ENGLISH_LANGS {
                let (disp, desc) = localize_optional_feature(lang, name).unwrap_or_else(|| {
                    panic!("Missing feature localization for '{}' in {:?}", name, lang)
                });
                assert!(!disp.trim().is_empty());
                assert!(!desc.trim().is_empty());
            }
        }
        // Prefix matching when DISM version suffix differs or is omitted
        assert!(localize_optional_feature(
            Language::Russian,
            "Browser.InternetExplorer~~~~0.0.99.0"
        )
        .is_some());
        assert!(localize_optional_feature(Language::Japanese, "App.StepsRecorder").is_some());

        assert_eq!(KNOWN_TELEMETRY_SERVICES.len(), 9);
        for (svc, _) in KNOWN_TELEMETRY_SERVICES {
            assert!(localize_telemetry_service(Language::English, svc).is_none());
            for lang in NON_ENGLISH_LANGS {
                let text = localize_telemetry_service(lang, svc).unwrap_or_else(|| {
                    panic!(
                        "Missing telemetry service localization for '{}' in {:?}",
                        svc, lang
                    )
                });
                assert!(!text.trim().is_empty());
            }
        }
        for lang in NON_ENGLISH_LANGS {
            assert!(localize_telemetry_service(lang, "Razer Synapse Service").is_some());
        }
    }

    #[test]
    fn test_power_schemes_and_ledger_tokens() {
        let schemes = [
            "balanced",
            "HIGH PERFORMANCE",
            "Power Saver",
            "ultimate performance",
            "WinBlast0 Ultimate Performance",
        ];
        for lang in Language::ALL {
            for s in schemes {
                let loc = localize_power_scheme_name(lang, s);
                assert!(!loc.trim().is_empty());
            }
            assert_eq!(
                localize_power_scheme_name(lang, "My Custom Plan"),
                "My Custom Plan"
            );
        }

        let tokens = [
            "__ABSENT__",
            "__VAL_ABSENT__",
            "installed",
            "removed",
            "enabled",
            "disabled",
            "unparked",
            "parked",
            "true",
            "false",
        ];
        for lang in Language::ALL {
            for tok in tokens {
                let loc = localize_ledger_token(lang, tok);
                assert!(!loc.trim().is_empty());
                assert_ne!(loc, "__ABSENT__");
                assert_ne!(loc, "__VAL_ABSENT__");
            }
            assert_eq!(localize_ledger_token(lang, "0x26"), "0x26");
            assert_eq!(localize_ledger_token(lang, "15000"), "15000");
            assert_eq!(localize_ledger_token(lang, "2|delayed=1"), "2|delayed=1");
        }
    }

    #[test]
    fn test_all_deep_opt_tweaks_localized_all_7_languages() {
        let deep_opt_toml = include_str!("../../../assets/rules/system_deep_opt.toml");
        let catalog = toml::from_str::<crate::core::risk::TweakCatalog>(deep_opt_toml)
            .expect("system_deep_opt.toml should parse cleanly");
        assert_eq!(
            catalog.tweaks.len(),
            25,
            "Expected 25 deep optimization tweaks"
        );

        for tweak in &catalog.tweaks {
            // English base lookup
            let en_title = tweak_title(&tweak.id);
            assert!(
                en_title.is_some(),
                "Missing English tweak_title for {}",
                tweak.id
            );
            let en_desc = tweak_description(&tweak.id);
            assert!(
                en_desc.is_some(),
                "Missing English tweak_description for {}",
                tweak.id
            );

            for lang in NON_ENGLISH_LANGS {
                let loc = localize_tweak(lang, &tweak.id).unwrap_or_else(|| {
                    panic!(
                        "Missing localization for tweak '{}' in {:?}",
                        tweak.id, lang
                    )
                });
                assert!(
                    !loc.title.trim().is_empty(),
                    "Empty localized title for '{}' in {:?}",
                    tweak.id,
                    lang
                );
                assert!(
                    !loc.description.trim().is_empty(),
                    "Empty localized description for '{}' in {:?}",
                    tweak.id,
                    lang
                );
                assert_eq!(
                    loc.broken_features.len(),
                    tweak.valuation.broken_features.len(),
                    "broken_features count mismatch for '{}' in {:?}",
                    tweak.id,
                    lang
                );
                for bf in loc.broken_features {
                    assert!(
                        !bf.trim().is_empty(),
                        "Empty broken_features entry for '{}' in {:?}",
                        tweak.id,
                        lang
                    );
                }
            }
        }
    }

    #[test]
    fn test_all_11_gaming_latency_ultra_tweaks_localized_all_7_languages() {
        let ultra_toml = include_str!("../../../assets/rules/gaming_latency_ultra.toml");
        let catalog = toml::from_str::<crate::core::risk::TweakCatalog>(ultra_toml)
            .expect("gaming_latency_ultra.toml should parse cleanly");
        assert_eq!(
            catalog.tweaks.len(),
            9,
            "Expected 9 gaming latency ultra tweaks"
        );

        for tweak in &catalog.tweaks {
            // English base lookup
            let en_title = tweak_title(&tweak.id);
            assert!(
                en_title.is_some(),
                "Missing English tweak_title for {}",
                tweak.id
            );
            let en_desc = tweak_description(&tweak.id);
            assert!(
                en_desc.is_some(),
                "Missing English tweak_description for {}",
                tweak.id
            );

            for lang in NON_ENGLISH_LANGS {
                let loc = localize_tweak(lang, &tweak.id).unwrap_or_else(|| {
                    panic!(
                        "Missing localization for tweak '{}' in {:?}",
                        tweak.id, lang
                    )
                });
                assert!(
                    !loc.title.trim().is_empty(),
                    "Empty localized title for '{}' in {:?}",
                    tweak.id,
                    lang
                );
                assert!(
                    !loc.description.trim().is_empty(),
                    "Empty localized description for '{}' in {:?}",
                    tweak.id,
                    lang
                );
                assert_eq!(
                    loc.broken_features.len(),
                    tweak.valuation.broken_features.len(),
                    "broken_features count mismatch for '{}' in {:?}",
                    tweak.id,
                    lang
                );
                for bf in loc.broken_features {
                    assert!(
                        !bf.trim().is_empty(),
                        "Empty broken_features entry for '{}' in {:?}",
                        tweak.id,
                        lang
                    );
                }
            }
        }
    }
}
