//! Texts of the Windows settings catalog in 8 languages (`assets/wintune/i18n.json`, compiled in).
//! Every list is in `Language` repr order: EN, TR, DE, FR, ES, RU, ZH, JA. English here must equal
//! the catalog (tested), so there is one source of truth for reviewers.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::core::error::{SettingError, WinBlastError};
use crate::core::extra_i18n::trf;
use crate::core::i18n::Language;
use crate::core::wintune_catalog::{self, SettingDefinition, SettingOption, SettingValue};

const DATA: &str = include_str!("../../assets/wintune/i18n.json");

type Texts = [String; 8];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingTexts {
    pub title: Texts,
    pub text: Texts,
    #[serde(default)]
    pub warning: Option<Texts>,
    #[serde(default)]
    pub options: HashMap<String, Texts>,
    /// Warnings of single options.
    #[serde(default)]
    pub option_warnings: HashMap<String, Texts>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub groups: HashMap<String, Texts>,
    /// Option labels shared by several settings (`on`, `off`).
    pub options: HashMap<String, Texts>,
    pub settings: HashMap<String, SettingTexts>,
}

/// Parse the compiled-in table; tests call this to see a parse error.
pub fn parse() -> Result<Table, serde_json::Error> {
    serde_json::from_str(DATA)
}

pub fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| {
        parse().unwrap_or_else(|e| {
            tracing::error!("settings translations unreadable: {e}");
            Table::default()
        })
    })
}

fn pick(t: &Texts, lang: Language) -> &str {
    &t[lang as usize]
}

pub fn title(def: &SettingDefinition, lang: Language) -> &str {
    table().settings.get(&def.id).map_or(def.title.as_str(), |t| pick(&t.title, lang))
}

pub fn text(def: &SettingDefinition, lang: Language) -> &str {
    table().settings.get(&def.id).map_or(def.text.as_str(), |t| pick(&t.text, lang))
}

pub fn warning(def: &SettingDefinition, lang: Language) -> &str {
    table()
        .settings
        .get(&def.id)
        .and_then(|t| t.warning.as_ref())
        .map_or(def.warning.as_deref().unwrap_or(""), |t| pick(t, lang))
}

/// Warning shown before choosing `v`: the option's own, or the setting's.
pub fn warning_of<'a>(def: &'a SettingDefinition, v: &SettingValue, lang: Language) -> &'a str {
    if let SettingValue::Option(id) = v {
        if let Some(own) = def.option(id).and_then(|o| o.warning.as_deref()) {
            return table()
                .settings
                .get(&def.id)
                .and_then(|t| t.option_warnings.get(id))
                .map_or(own, |t| pick(t, lang));
        }
    }
    warning(def, lang)
}

pub fn option<'a>(def: &'a SettingDefinition, opt: &'a SettingOption, lang: Language) -> &'a str {
    let t = table();
    t.settings
        .get(&def.id)
        .and_then(|s| s.options.get(&opt.id))
        .or_else(|| t.options.get(&opt.id))
        .map_or(opt.title.as_str(), |t| pick(t, lang))
}

pub fn group(id: &str, lang: Language) -> &str {
    table().groups.get(id).map_or(id, |t| pick(t, lang))
}

/// Localized title of a `setting:<id>` ledger owner; `None` when it is not a setting.
pub fn ledger_title(owner: &str, lang: Language) -> Option<&str> {
    if owner == crate::tools::dns_config::LEDGER_ID {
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

    /// A missing translation, or an English text that differs from the catalog, fails here.
    #[test]
    fn every_text_exists_in_all_languages_and_english_matches() {
        let t = parse().expect("i18n.json");
        let full = |what: &str, texts: &Texts, english: &str| {
            assert_eq!(texts[0], english, "{what}: English differs from the catalog");
            assert!(texts.iter().all(|s| !s.trim().is_empty()), "{what}: empty text");
        };
        for d in catalog() {
            let s = t.settings.get(&d.id).unwrap_or_else(|| panic!("{}: no texts", d.id));
            full(&d.id, &s.title, &d.title);
            full(&d.id, &s.text, &d.text);
            match (&d.warning, &s.warning) {
                (Some(w), Some(texts)) => full(&d.id, texts, w),
                (None, None) => {}
                _ => panic!("{}: warning missing or left over", d.id),
            }
            for o in &d.options {
                let texts = s
                    .options
                    .get(&o.id)
                    .or_else(|| t.options.get(&o.id))
                    .unwrap_or_else(|| panic!("{}/{}: no option texts", d.id, o.id));
                full(&format!("{}/{}", d.id, o.id), texts, &o.title);
                match (&o.warning, s.option_warnings.get(&o.id)) {
                    (Some(w), Some(texts)) => full(&format!("{}/{} warning", d.id, o.id), texts, w),
                    (None, None) => {}
                    _ => panic!("{}/{}: warning missing or left over", d.id, o.id),
                }
            }
            let g = t.groups.get(&d.group).unwrap_or_else(|| panic!("group {} untranslated", d.group));
            assert!(g.iter().all(|s| !s.trim().is_empty()));
            // Options of one setting must stay distinguishable in every language.
            for lang in Language::ALL {
                let mut seen = std::collections::HashSet::new();
                for o in &d.options {
                    assert!(seen.insert(option(d, o, lang)), "{}: two options named alike in {lang:?}", d.id);
                }
            }
        }
        for id in t.settings.keys() {
            assert!(find(id).is_some(), "texts for unknown setting {id}");
        }
        for g in t.groups.keys() {
            assert!(catalog().iter().any(|d| &d.group == g), "texts for unused group {g}");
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
