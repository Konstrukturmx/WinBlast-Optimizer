//! Texts of the Windows settings catalog in 8 languages, from the language files
//! (`assets/i18n/<code>.toml`, sections `[wintune_*]`). English there must equal the catalog
//! (tested), so there is one source of truth for reviewers.

use crate::core::error::{SettingError, WinBlastError};
use crate::core::extra_i18n::trf;
use crate::core::i18n::Language;
use crate::core::lang_files;
use crate::core::wintune_catalog::{self, SettingDefinition, SettingOption, SettingValue};

/// Language-file sections; option sections use the key `"<setting id>/<option id>"`.
pub const GROUP: &str = "wintune_group";
pub const SHARED_OPTION: &str = "wintune_option";
pub const TITLE: &str = "wintune_title";
pub const TEXT: &str = "wintune_text";
pub const WARNING: &str = "wintune_warning";
pub const SETTING_OPTION: &str = "wintune_setting_option";
pub const OPTION_WARNING: &str = "wintune_option_warning";

fn option_key(def: &SettingDefinition, option_id: &str) -> String {
    format!("{}/{}", def.id, option_id)
}

pub fn title(def: &SettingDefinition, lang: Language) -> &str {
    lang_files::text(lang, TITLE, &def.id).unwrap_or(def.title.as_str())
}

pub fn text(def: &SettingDefinition, lang: Language) -> &str {
    lang_files::text(lang, TEXT, &def.id).unwrap_or(def.text.as_str())
}

pub fn warning(def: &SettingDefinition, lang: Language) -> &str {
    lang_files::text(lang, WARNING, &def.id).unwrap_or(def.warning.as_deref().unwrap_or(""))
}

/// Warning shown before choosing `v`: the option's own, or the setting's.
pub fn warning_of<'a>(def: &'a SettingDefinition, v: &SettingValue, lang: Language) -> &'a str {
    if let SettingValue::Option(id) = v {
        if let Some(own) = def.option(id).and_then(|o| o.warning.as_deref()) {
            return lang_files::text(lang, OPTION_WARNING, &option_key(def, id)).unwrap_or(own);
        }
    }
    warning(def, lang)
}

pub fn option<'a>(def: &'a SettingDefinition, opt: &'a SettingOption, lang: Language) -> &'a str {
    lang_files::text(lang, SETTING_OPTION, &option_key(def, &opt.id))
        .or_else(|| lang_files::text(lang, SHARED_OPTION, &opt.id))
        .unwrap_or(opt.title.as_str())
}

pub fn group(id: &str, lang: Language) -> &str {
    lang_files::text(lang, GROUP, id).unwrap_or(id)
}

/// Localized title of a `setting:<id>` ledger owner; `None` when it is not a setting.
pub fn ledger_title(owner: &str, lang: Language) -> Option<&str> {
    if owner == crate::core::model::DNS_LEDGER_ID {
        return crate::core::extra_i18n::tr_extra(lang, "DnsTitle");
    }
    let id = owner.strip_prefix(wintune_catalog::LEDGER_PREFIX)?;
    Some(wintune_catalog::find(id).map_or(id, |d| title(d, lang)))
}

/// Name of whatever recorded a ledger row: a setting, a tweak, or else its id.
pub fn owner_title(owner: &str, lang: Language) -> &str {
    ledger_title(owner, lang)
        .or_else(|| crate::core::tweak_i18n::localize_tweak(lang, owner).map(|t| t.title))
        .or_else(|| crate::core::risk::embedded_title(owner))
        .unwrap_or(owner)
}

/// Engine error in the user's language. Errors without their own text keep their English one.
pub fn error_text(e: &WinBlastError, lang: Language) -> String {
    let WinBlastError::Setting(e) = e else {
        return e.to_string();
    };
    match e {
        SettingError::ManagedByPolicy(p) => trf(lang, "WtErrPolicy", &[p]),
        SettingError::OtherUser => trf(lang, "WtErrOtherUser", &[]),
        SettingError::NotAvailable => trf(lang, "WtErrNotAvailable", &[]),
        SettingError::Unreadable(d) => trf(lang, "WtErrUnreadable", &[d]),
        SettingError::NotKept => trf(lang, "WtErrNotKept", &[]),
        SettingError::NotKeptNotUndone(n) => trf(lang, "WtErrNotKeptNotUndone", &[&n.to_string()]),
        SettingError::OutOfRange { min, max, value } => trf(
            lang,
            "WtErrRange",
            &[&min.to_string(), &max.to_string(), &value.to_string()],
        ),
        SettingError::NotAllowed(v) => trf(lang, "WtErrNotAllowed", &[&v.to_string()]),
        SettingError::WrongValue => trf(lang, "WtErrWrongValue", &[]),
        SettingError::OwnedByCooling => trf(lang, "WtErrCooling", &[]),
        SettingError::RemoteSession => trf(lang, "WtErrRemote", &[]),
        SettingError::ReadOnly => trf(lang, "WtErrReadOnly", &[]),
        SettingError::BelowOther { other, limit } | SettingError::AboveOther { other, limit } => {
            let key = if matches!(e, SettingError::BelowOther { .. }) { "WtErrBelow" } else { "WtErrAbove" };
            let name = wintune_catalog::find(other).map_or(other.as_str(), |d| title(d, lang));
            trf(lang, key, &[name, &limit.to_string()])
        }
        SettingError::ForeignType(p) => trf(lang, "WtErrForeignType", &[p]),
        SettingError::ChangedLater { owner, entry } => {
            let name = owner_title(owner, lang);
            trf(lang, "WtErrChangedLater", &[name, &entry.to_string()])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::wintune_catalog::{catalog, find};

    /// A missing translation, or an English text that differs from the catalog, fails here; so
    /// does a text no setting uses.
    #[test]
    fn every_text_exists_in_all_languages_and_english_matches() {
        let full = |what: &str, section: &str, key: &str, english: &str| {
            assert_eq!(
                lang_files::own(Language::English, section, key),
                Some(english),
                "{what}: English differs from the catalog"
            );
            for lang in Language::ALL {
                let t = lang_files::own(lang, section, key)
                    .unwrap_or_else(|| panic!("{what}: [{section}] {key} missing in {lang:?}"));
                assert!(!t.trim().is_empty(), "{what}: empty text in {lang:?}");
            }
        };
        let has = |lang: Language, section: &str, key: &str| lang_files::own(lang, section, key).is_some();
        for d in catalog() {
            full(&d.id, TITLE, &d.id, &d.title);
            full(&d.id, TEXT, &d.id, &d.text);
            match &d.warning {
                Some(w) => full(&d.id, WARNING, &d.id, w),
                None => assert!(
                    Language::ALL.iter().all(|l| !has(*l, WARNING, &d.id)),
                    "{}: warning left over",
                    d.id
                ),
            }
            for o in &d.options {
                let key = option_key(d, &o.id);
                if has(Language::English, SETTING_OPTION, &key) {
                    full(&key, SETTING_OPTION, &key, &o.title);
                } else {
                    full(&key, SHARED_OPTION, &o.id, &o.title);
                }
                match &o.warning {
                    Some(w) => full(&format!("{key} warning"), OPTION_WARNING, &key, w),
                    None => assert!(
                        Language::ALL.iter().all(|l| !has(*l, OPTION_WARNING, &key)),
                        "{key}: warning left over"
                    ),
                }
            }
            for lang in Language::ALL {
                let g = lang_files::own(lang, GROUP, &d.group)
                    .unwrap_or_else(|| panic!("group {} untranslated in {lang:?}", d.group));
                assert!(!g.trim().is_empty());
            }
            // Options of one setting must stay distinguishable in every language.
            for lang in Language::ALL {
                let mut seen = std::collections::HashSet::new();
                for o in &d.options {
                    assert!(seen.insert(option(d, o, lang)), "{}: two options named alike in {lang:?}", d.id);
                }
            }
        }
        for lang in Language::ALL {
            let f = lang_files::file(lang);
            for section in [TITLE, TEXT, WARNING] {
                for id in f.keys(section) {
                    assert!(find(id).is_some(), "{lang:?} [{section}]: texts for unknown setting {id}");
                }
            }
            for section in [SETTING_OPTION, OPTION_WARNING] {
                for key in f.keys(section) {
                    let known = key
                        .split_once('/')
                        .and_then(|(id, o)| find(id).and_then(|d| d.option(o)))
                        .is_some();
                    assert!(known, "{lang:?} [{section}]: texts for unknown option {key}");
                }
            }
            for g in f.keys(GROUP) {
                assert!(catalog().iter().any(|d| d.group == g), "{lang:?}: texts for unused group {g}");
            }
            for o in f.keys(SHARED_OPTION) {
                assert!(
                    catalog().iter().any(|d| d.options.iter().any(|x| x.id == o)),
                    "{lang:?}: texts for unused option {o}"
                );
            }
        }
    }

    #[test]
    fn errors_are_localized_with_their_details() {
        let e = WinBlastError::from(SettingError::OutOfRange { min: 1, max: 5, value: 9 });
        for lang in Language::ALL {
            let s = error_text(&e, lang);
            assert!(s.contains('1') && s.contains('5') && s.contains('9'), "{lang:?}: {s}");
        }
        let e = WinBlastError::from(SettingError::ChangedLater {
            owner: "setting:power_display_off".into(),
            entry: 7,
        });
        assert!(error_text(&e, Language::German).contains("Bildschirm"));
        assert!(error_text(&e, Language::English).contains("#7"));
    }
}
