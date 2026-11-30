//! Plain-language tweak explanations and estimated heat / fan / speed impact (v1.7.2).
//!
//! Data: \`assets/explain/tweaks.json\` (compiled in), one entry per catalog tweak id plus the
//! non-catalog \`cpu_unpark_all\` action. Impacts are integer ESTIMATES from -3 to 3 of what the
//! user notices after applying: heat (+ = hotter CPU), fan (+ = louder), speed (+ = faster).

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::core::i18n::Language;

const DATA: &str = include_str!("../../assets/explain/tweaks.json");

#[derive(Debug, Clone, Deserialize)]
struct Raw {
    temp: i8,
    fan: i8,
    perf: i8,
    en: String,
    tr: String,
    de: String,
    fr: String,
    es: String,
    ru: String,
    zh: String,
    ja: String,
}

/// Estimated impact of applying a tweak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Impact {
    pub heat: i8,
    pub fan: i8,
    pub speed: i8,
}

#[derive(Debug, Clone)]
pub struct Explain {
    pub impact: Impact,
    /// Texts in \`Language\` repr order: EN, TR, DE, FR, ES, RU, ZH, JA.
    pub text: [String; 8],
}

fn table() -> &'static HashMap<String, Explain> {
    static T: OnceLock<HashMap<String, Explain>> = OnceLock::new();
    T.get_or_init(|| {
        let raw: HashMap<String, Raw> = serde_json::from_str(DATA).unwrap_or_else(|e| {
            tracing::error!("tweak explanations unreadable: {e}");
            HashMap::new()
        });
        raw.into_iter()
            .map(|(k, r)| {
                let c = |v: i8| v.clamp(-3, 3);
                (
                    k,
                    Explain {
                        impact: Impact { heat: c(r.temp), fan: c(r.fan), speed: c(r.perf) },
                        text: [r.en, r.tr, r.de, r.fr, r.es, r.ru, r.zh, r.ja],
                    },
                )
            })
            .collect()
    })
}

pub fn get(id: &str) -> Option<&'static Explain> {
    table().get(id)
}

/// Estimated impact; \`Impact::default()\` (all zero) for an unknown id.
pub fn impact(id: &str) -> Impact {
    get(id).map(|e| e.impact).unwrap_or_default()
}

/// Child-friendly explanation in \`lang\` (English if that language's text is missing).
pub fn text(id: &str, lang: Language) -> Option<&'static str> {
    let e = get(id)?;
    let t = e.text[(lang as usize).min(7)].as_str();
    Some(if t.trim().is_empty() { e.text[0].as_str() } else { t })
}

/// Number of entries (for tests / diagnostics).
pub fn len() -> usize {
    table().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_tweak_has_explanation_and_impact() {
        let tweaks = crate::core::risk::load_embedded_rules();
        assert!(tweaks.len() >= 200);
        let mut missing = Vec::new();
        for t in &tweaks {
            match get(&t.id) {
                None => missing.push(t.id.clone()),
                Some(e) => {
                    for (i, s) in e.text.iter().enumerate() {
                        assert!(!s.trim().is_empty(), "{}: empty text for language {i}", t.id);
                        assert!(s.chars().count() <= 260, "{}: text too long for language {i}", t.id);
                    }
                    for v in [e.impact.heat, e.impact.fan, e.impact.speed] {
                        assert!((-3..=3).contains(&v), "{}: impact out of range", t.id);
                    }
                }
            }
        }
        assert!(missing.is_empty(), "tweaks without explanation: {missing:?}");
        assert!(get("cpu_unpark_all").is_some(), "core unpark needs an explanation");
    }

    /// Every action recorded in the change ledger under its own id (not a catalog tweak) must be
    /// explained too: scan `record_then_change(..., "<id>", ...)` call sites in src/.
    #[test]
    fn every_ledger_action_id_has_explanation() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![root];
        let mut missing = Vec::new();
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                if p.extension().is_none_or(|x| x != "rs") {
                    continue;
                }
                let src = std::fs::read_to_string(&p).unwrap_or_default();
                for (i, _) in src.match_indices("record_then_change(") {
                    // The tweak id is the first string literal after the ledger argument.
                    let tail = &src[i..src.len().min(i + 400)];
                    if let Some(q) = tail.find('"') {
                        let rest = &tail[q + 1..];
                        if let Some(end) = rest.find('"') {
                            let id = &rest[..end];
                            let is_id = !id.is_empty()
                                && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
                            if is_id && get(id).is_none() && id != "thermal_mode" && !id.starts_with("test") {
                                missing.push(format!("{}: {id}", p.display()));
                            }
                        }
                    }
                }
            }
        }
        assert!(missing.is_empty(), "ledger actions without explanation: {missing:?}");
    }

    #[test]
    fn unpark_is_rated_hot_and_lookup_falls_back() {
        let i = impact("cpu_unpark_all");
        assert!(i.heat >= 2 && i.fan >= 2);
        assert_eq!(impact("no_such_tweak"), Impact::default());
        assert!(text("cpu_unpark_all", Language::Japanese).is_some());
    }

    #[test]
    fn accented_languages_are_not_transliterated() {
        // German without any umlaut/ß across the whole catalog means the text was ASCII-fied.
        let de_native = table().values().filter(|e| !e.text[2].is_ascii()).count();
        assert!(de_native * 2 > len(), "German explanations look transliterated");
        let tr_native = table().values().filter(|e| !e.text[1].is_ascii()).count();
        assert!(tr_native * 2 > len(), "Turkish explanations look transliterated");
    }
}
