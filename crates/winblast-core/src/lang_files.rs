//! The translated texts: one TOML file per language in `assets/i18n/` (`en.toml` describes the
//! format). The files are compiled in and each is parsed the first time a text of that language
//! is needed. A key that a language file lacks falls back to English.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::i18n::Language;

/// File contents in `Language` repr order: EN, TR, DE, FR, ES, RU, ZH, JA.
const SOURCES: [&str; 8] = [
    include_str!("../../../assets/i18n/en.toml"),
    include_str!("../../../assets/i18n/tr.toml"),
    include_str!("../../../assets/i18n/de.toml"),
    include_str!("../../../assets/i18n/fr.toml"),
    include_str!("../../../assets/i18n/es.toml"),
    include_str!("../../../assets/i18n/ru.toml"),
    include_str!("../../../assets/i18n/zh.toml"),
    include_str!("../../../assets/i18n/ja.toml"),
];

/// Every section a language file may have (en.toml describes each).
pub const SECTIONS: &[&str] = &[
    "ui",
    "view",
    "extra",
    "status",
    "scan_detail",
    "service_start_mode",
    "feature_state",
    "task_state",
    "ledger_action",
    "error_prefix",
    "error_text",
    "tweak_title",
    "tweak_desc",
    "tweak_broken",
    "category",
    "sub_category",
    "winget_category",
    "winget_desc",
    "feature_name",
    "feature_desc",
    "telemetry_service",
    "power_scheme",
    "ledger_token",
    "explain",
    "wintune_group",
    "wintune_option",
    "wintune_title",
    "wintune_text",
    "wintune_warning",
    "wintune_setting_option",
    "wintune_option_warning",
];

/// One value: a text, or a list of texts (e.g. the features a tweak breaks).
#[derive(Debug)]
pub enum Value {
    Text(String),
    List(&'static [&'static str]),
}

/// One parsed language file: section, then key, then value.
#[derive(Debug, Default)]
pub struct LangFile {
    sections: HashMap<String, HashMap<String, Value>>,
}

impl LangFile {
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        match self.sections.get(section)?.get(key)? {
            Value::Text(s) => Some(s),
            Value::List(_) => None,
        }
    }

    pub fn list(&self, section: &str, key: &str) -> Option<&'static [&'static str]> {
        match self.sections.get(section)?.get(key)? {
            Value::List(l) => Some(l),
            Value::Text(_) => None,
        }
    }

    /// Keys of one section (any order); empty when the section is missing.
    pub fn keys<'a>(&'a self, section: &str) -> impl Iterator<Item = &'a str> + 'a {
        self.sections.get(section).into_iter().flat_map(|s| s.keys().map(String::as_str))
    }

    pub fn sections(&self) -> impl Iterator<Item = &str> {
        self.sections.keys().map(String::as_str)
    }
}

/// Parse one language file. Every top-level entry must be a section (table) whose values are
/// strings or arrays of strings.
pub fn parse(src: &str) -> Result<LangFile, String> {
    let table: toml::Table = toml::from_str(src).map_err(|e| e.to_string())?;
    let mut sections = HashMap::with_capacity(table.len());
    for (name, section) in table {
        let toml::Value::Table(entries) = section else {
            return Err(format!("`{name}` is not a section"));
        };
        let mut out = HashMap::with_capacity(entries.len());
        for (key, value) in entries {
            let value = match value {
                toml::Value::String(s) => Value::Text(s),
                toml::Value::Array(items) => {
                    let mut list = Vec::with_capacity(items.len());
                    for item in items {
                        let toml::Value::String(s) = item else {
                            return Err(format!("[{name}] {key}: list items must be texts"));
                        };
                        // Parsed once per language and kept for the whole run.
                        list.push(&*Box::leak(s.into_boxed_str()));
                    }
                    Value::List(Box::leak(list.into_boxed_slice()))
                }
                _ => return Err(format!("[{name}] {key}: expected a text or a list of texts")),
            };
            out.insert(key, value);
        }
        sections.insert(name, out);
    }
    Ok(LangFile { sections })
}

/// Raw file text of a language (for tests).
pub fn source(lang: Language) -> &'static str {
    SOURCES[lang as usize]
}

/// The parsed file of `lang`; an unreadable file is logged and treated as empty.
pub fn file(lang: Language) -> &'static LangFile {
    static FILES: [OnceLock<LangFile>; 8] = [const { OnceLock::new() }; 8];
    FILES[lang as usize].get_or_init(|| {
        parse(source(lang)).unwrap_or_else(|e| {
            tracing::error!("assets/i18n/{}.toml unreadable: {e}", lang.code());
            LangFile::default()
        })
    })
}

/// Text in `lang` only (no fallback).
pub fn own(lang: Language, section: &str, key: &str) -> Option<&'static str> {
    file(lang).get(section, key)
}

/// Text in `lang`, else in English; `None` if English lacks it too.
pub fn text(lang: Language, section: &str, key: &str) -> Option<&'static str> {
    own(lang, section, key).or_else(|| {
        if lang == Language::English {
            None
        } else {
            own(Language::English, section, key)
        }
    })
}

/// List in `lang` only (no fallback).
pub fn own_list(lang: Language, section: &str, key: &str) -> Option<&'static [&'static str]> {
    file(lang).list(section, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_file_parses() {
        for lang in Language::ALL {
            if let Err(e) = parse(source(lang)) {
                panic!("assets/i18n/{}.toml: {e}", lang.code());
            }
        }
    }

    #[test]
    fn bad_files_are_rejected() {
        assert!(parse("x = 1").is_err());
        assert!(parse("[a]\nb = 1").is_err());
        assert!(parse("[a]\nb = [1]").is_err());
        assert!(parse("[a]\nb = \"ok\"\nc = [\"x\", \"y\"]").is_ok());
    }

    #[test]
    fn escapes_and_fallback() {
        let f = parse("[s]\nk = \"a \\\"q\\\" \\\\ \\n \\t {0}\"\nl = [\"x\"]").unwrap();
        assert_eq!(f.get("s", "k"), Some("a \"q\" \\ \n \t {0}"));
        assert_eq!(f.list("s", "l"), Some(&["x"][..]));
        assert_eq!(f.get("s", "l"), None);
        assert_eq!(f.get("t", "k"), None);
        // A key every file has, and the English fallback for a key no file has.
        assert_eq!(text(Language::German, "ui", "AppTitle"), Some("WinBlast Optimizer"));
        assert_eq!(text(Language::German, "ui", "NoSuchKey"), None);
    }
}
