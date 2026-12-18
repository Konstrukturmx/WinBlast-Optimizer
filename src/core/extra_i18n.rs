//! Keyed strings (v1.7.2+): core parking hints, thermal & fan modes, impact dots and more. The
//! texts of all 8 languages are in `assets/i18n/<code>.toml`, section `[extra]`; `en.toml` defines
//! the keys. `{0}`, `{1}` … are positional placeholders filled by [`fill`].

use crate::core::i18n::Language;
use crate::core::lang_files;

/// Language-file section of these strings.
pub const SECTION: &str = "extra";

/// Look up a keyed string (English if `lang` lacks it); `None` if the key is unknown.
pub fn tr_extra(lang: Language, key: &str) -> Option<&'static str> {
    lang_files::text(lang, SECTION, key)
}

/// True if `key` exists in this catalog.
pub fn is_extra_key(key: &str) -> bool {
    lang_files::own(Language::English, SECTION, key).is_some()
}

/// Replace `{0}`, `{1}` … with `args`.
pub fn fill(template: &str, args: &[&str]) -> String {
    // One pass over the template: a "{1}" inside an argument stays as it is.
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        let arg = (digits > 0 && after.as_bytes().get(digits) == Some(&b'}'))
            .then(|| after[..digits].parse::<usize>().ok())
            .flatten()
            .and_then(|i| args.get(i));
        match arg {
            Some(a) => {
                out.push_str(a);
                rest = &after[digits + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Localized + filled; unknown keys echo the key so a gap is visible.
pub fn trf(lang: Language, key: &str, args: &[&str]) -> String {
    fill(tr_extra(lang, key).unwrap_or(key), args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_does_not_expand_placeholders_inside_arguments() {
        assert_eq!(fill("{0}-{1}", &["{1}", "x"]), "{1}-x");
        assert_eq!(fill("{0} {2} {x} {", &["a"]), "a {2} {x} {");
        assert_eq!(fill("{10}", &["a"]), "{10}");
    }

    fn placeholders(s: &str) -> Vec<String> {
        let mut v: Vec<String> = (0..10)
            .map(|i| format!("{{{i}}}"))
            .filter(|p| s.contains(p.as_str()))
            .collect();
        v.sort();
        v
    }

    /// Keys are unique by construction: a TOML file with a key twice does not parse.
    #[test]
    fn keys_unique_texts_nonempty_placeholders_consistent() {
        let en = lang_files::file(Language::English);
        assert!(en.keys(SECTION).count() > 300);
        for key in en.keys(SECTION) {
            let p0 = placeholders(en.get(SECTION, key).unwrap());
            for lang in Language::ALL {
                let t = lang_files::own(lang, SECTION, key)
                    .unwrap_or_else(|| panic!("{key}: missing for {lang:?}"));
                assert!(!t.trim().is_empty(), "{key}: empty text for {lang:?}");
                assert_eq!(placeholders(t), p0, "{key}: placeholder mismatch in {lang:?}");
            }
        }
    }

    #[test]
    fn lookup_and_fill() {
        assert_eq!(tr_extra(Language::German, "ParkingPlanLabel"), Some("Energiesparplan"));
        assert!(tr_extra(Language::English, "NoSuchKey").is_none());
        assert_eq!(fill("a {0} b {1}", &["x", "y"]), "a x b y");
        assert!(trf(Language::English, "ParkingHintAllowed", &["10"]).contains("10%"));
    }
}
