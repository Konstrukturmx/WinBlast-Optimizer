//! TEMPORARY (2.0 M1): walks the old Rust text tables through their own API and writes
//! assets/i18n/<code>.toml (`WB_I18N_DUMP=1 cargo test i18n_dump`). The compare test checks that
//! every text read back from the files is byte for byte the old one.

use std::collections::HashMap;

use strum::VariantArray;

use crate::core::i18n::{I18n, Language, TextKey};
use crate::core::view_i18n::{tr_view, ViewTextKey};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum V {
    T(String),
    L(Vec<String>),
}

pub(crate) struct Sec {
    pub name: &'static str,
    pub rows: Vec<(String, [Option<V>; 8])>,
}

fn none8() -> [Option<V>; 8] {
    [(); 8].map(|_| None)
}

fn all8(f: impl Fn(Language) -> String) -> [Option<V>; 8] {
    Language::ALL.map(|l| Some(V::T(f(l))))
}

fn sec(name: &'static str) -> Sec {
    Sec { name, rows: Vec::new() }
}

fn seven(en: Option<&str>, vals: [&str; 7]) -> [Option<V>; 8] {
    let mut r = none8();
    r[0] = en.map(|s| V::T(s.to_string()));
    for (i, v) in vals.iter().enumerate() {
        r[i + 1] = Some(V::T(v.to_string()));
    }
    r
}

pub(crate) fn collect() -> Vec<Sec> {
    use crate::core::tweak_i18n as tw;
    let mut out = Vec::new();

    let mut s = sec("ui");
    for k in TextKey::VARIANTS {
        let name: &'static str = k.into();
        s.rows.push((name.to_string(), all8(|l| I18n::translate(l, *k).to_string())));
    }
    out.push(s);

    let mut s = sec("view");
    for k in ViewTextKey::VARIANTS {
        if *k == ViewTextKey::COUNT {
            continue;
        }
        let name: &'static str = k.into();
        s.rows.push((name.to_string(), all8(|l| tr_view(l, *k).to_string())));
    }
    out.push(s);

    let mut s = sec("extra");
    for (k, t) in crate::core::extra_i18n::EXTRA {
        s.rows.push((k.to_string(), t.map(|x| Some(V::T(x.to_string())))));
    }
    out.push(s);

    for name in [
        "status",
        "scan_detail",
        "service_start_mode",
        "feature_state",
        "task_state",
        "ledger_action",
        "error_prefix",
        "error_text",
    ] {
        let mut s = sec(name);
        for (section, key, texts) in crate::core::i18n_legacy::STATUS {
            if *section == name {
                s.rows.push((key.to_string(), texts.map(|x| Some(V::T(x.to_string())))));
            }
        }
        out.push(s);
    }

    let ids = crate::core::i18n_legacy::TWEAK_IDS;
    let mut title = sec("tweak_title");
    let mut desc = sec("tweak_desc");
    let mut broken = sec("tweak_broken");
    for id in ids {
        let mut t = none8();
        let mut d = none8();
        let mut b = none8();
        t[0] = tw::tweak_title(id).map(|x| V::T(x.to_string()));
        d[0] = tw::tweak_description(id).map(|x| V::T(x.to_string()));
        for lang in &Language::ALL[1..] {
            if let Some(lt) = tw::localize_tweak(*lang, id) {
                t[*lang as usize] = Some(V::T(lt.title.to_string()));
                d[*lang as usize] = Some(V::T(lt.description.to_string()));
                if !lt.broken_features.is_empty() {
                    b[*lang as usize] =
                        Some(V::L(lt.broken_features.iter().map(|x| x.to_string()).collect()));
                }
            }
        }
        title.rows.push((id.to_string(), t));
        desc.rows.push((id.to_string(), d));
        broken.rows.push((id.to_string(), b));
    }
    out.extend([title, desc, broken]);

    let mut s = sec("category");
    for (k, v) in tw::CATEGORY_TABLE {
        s.rows.push((k.to_string(), seven(Some(k), *v)));
    }
    out.push(s);
    let mut s = sec("sub_category");
    for (k, v) in tw::SUB_CATEGORY_TABLE {
        s.rows.push((k.to_string(), seven(Some(k), *v)));
    }
    out.push(s);
    let mut cat = sec("winget_category");
    let mut wdesc = sec("winget_desc");
    for (k, v) in tw::WINGET_TABLE {
        cat.rows.push((k.to_string(), seven(None, v.map(|p| p.0))));
        wdesc.rows.push((k.to_string(), seven(None, v.map(|p| p.1))));
    }
    out.extend([cat, wdesc]);
    let mut name = sec("feature_name");
    let mut fdesc = sec("feature_desc");
    for (k, v) in tw::OPTIONAL_FEATURES_TABLE {
        name.rows.push((k.to_string(), seven(None, v.map(|p| p.0))));
        fdesc.rows.push((k.to_string(), seven(None, v.map(|p| p.1))));
    }
    out.extend([name, fdesc]);
    let mut s = sec("telemetry_service");
    for (k, v) in tw::TELEMETRY_SERVICE_TABLE {
        s.rows.push((k.to_string(), seven(None, *v)));
    }
    out.push(s);
    let mut s = sec("power_scheme");
    for (k, v) in tw::POWER_SCHEME_TABLE {
        s.rows.push((k.to_string(), seven(Some(k), *v)));
    }
    out.push(s);
    let mut s = sec("ledger_token");
    for (k, v) in tw::LEDGER_TOKEN_TABLE {
        s.rows.push((k.to_string(), v.map(|x| Some(V::T(x.to_string())))));
    }
    out.push(s);

    let raw: HashMap<String, HashMap<String, serde_json::Value>> =
        serde_json::from_str(include_str!("../../assets/explain/tweaks.json")).unwrap();
    let mut s = sec("explain");
    for id in crate::core::i18n_legacy::EXPLAIN_IDS {
        let e = &raw[*id];
        s.rows.push((
            id.to_string(),
            Language::ALL.map(|l| Some(V::T(e[l.code()].as_str().unwrap().to_string()))),
        ));
    }
    assert_eq!(s.rows.len(), raw.len());
    out.push(s);

    let t = crate::core::wintune_i18n::parse().unwrap();
    let cat = crate::core::wintune_catalog::catalog();
    let texts = |x: &[String; 8]| x.clone().map(|s| Some(V::T(s)));
    let mut group_ids: Vec<&String> = Vec::new();
    for d in cat {
        if t.groups.contains_key(&d.group) && !group_ids.contains(&&d.group) {
            group_ids.push(&d.group);
        }
    }
    let mut rest: Vec<&String> = t.groups.keys().filter(|g| !group_ids.contains(g)).collect();
    rest.sort();
    group_ids.extend(rest);
    let mut s = sec("wintune_group");
    for g in group_ids {
        s.rows.push((g.clone(), texts(&t.groups[g])));
    }
    out.push(s);
    let mut opts: Vec<&String> = t.options.keys().collect();
    opts.sort();
    let mut s = sec("wintune_option");
    for o in opts {
        s.rows.push((o.clone(), texts(&t.options[o])));
    }
    out.push(s);
    let mut setting_ids: Vec<&String> =
        cat.iter().map(|d| &d.id).filter(|id| t.settings.contains_key(*id)).collect();
    let mut rest: Vec<&String> = t.settings.keys().filter(|k| !setting_ids.contains(k)).collect();
    rest.sort();
    setting_ids.extend(rest);
    let mut title = sec("wintune_title");
    let mut text = sec("wintune_text");
    let mut warning = sec("wintune_warning");
    let mut sopt = sec("wintune_setting_option");
    let mut owarn = sec("wintune_option_warning");
    for id in setting_ids {
        let st = &t.settings[id];
        title.rows.push((id.clone(), texts(&st.title)));
        text.rows.push((id.clone(), texts(&st.text)));
        if let Some(w) = &st.warning {
            warning.rows.push((id.clone(), texts(w)));
        }
        let order: Vec<String> = crate::core::wintune_catalog::find(id)
            .map(|d| d.options.iter().map(|o| o.id.clone()).collect())
            .unwrap_or_default();
        let sorted = |m: &HashMap<String, [String; 8]>| {
            let mut keys: Vec<String> = order.iter().filter(|o| m.contains_key(*o)).cloned().collect();
            let mut rest: Vec<String> = m.keys().filter(|k| !keys.contains(k)).cloned().collect();
            rest.sort();
            keys.extend(rest);
            keys
        };
        for o in sorted(&st.options) {
            sopt.rows.push((format!("{id}/{o}"), texts(&st.options[&o])));
        }
        for o in sorted(&st.option_warnings) {
            owarn.rows.push((format!("{id}/{o}"), texts(&st.option_warnings[&o])));
        }
    }
    out.extend([title, text, warning, sopt, owarn]);
    out
}

pub(crate) fn quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => o.push_str(&format!("\\u{:04X}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub(crate) fn key(k: &str) -> String {
    if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        k.to_string()
    } else {
        quote(k)
    }
}

const EN_HEADER: &str = include_str!("i18n_dump_header.txt");

pub(crate) fn render(lang: Language, secs: &[Sec]) -> String {
    let mut o = String::new();
    if lang == Language::English {
        o.push_str(EN_HEADER);
    } else {
        o.push_str(&format!(
            "# WinBlast0 texts in {} ({}). The format is described at the top of en.toml.\n",
            lang.label(),
            lang.code()
        ));
    }
    for s in secs {
        let rows: Vec<_> = s.rows.iter().filter_map(|(k, v)| v[lang as usize].as_ref().map(|v| (k, v))).collect();
        if rows.is_empty() {
            continue;
        }
        o.push_str(&format!("\n[{}]\n", s.name));
        for (k, v) in rows {
            let val = match v {
                V::T(t) => quote(t),
                V::L(l) => format!("[{}]", l.iter().map(|x| quote(x)).collect::<Vec<_>>().join(", ")),
            };
            o.push_str(&format!("{} = {}\n", key(k), val));
        }
    }
    o.replace('\n', "\r\n")
}

#[test]
fn i18n_dump() {
    if std::env::var("WB_I18N_DUMP").is_err() {
        return;
    }
    let secs = collect();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/i18n");
    std::fs::create_dir_all(&dir).unwrap();
    for lang in Language::ALL {
        std::fs::write(dir.join(format!("{}.toml", lang.code())), render(lang, &secs)).unwrap();
    }
}

/// Every old text, read back from the files, is byte for byte the same; and the files hold
/// nothing else.
#[test]
fn i18n_files_equal_old_tables() {
    let secs = collect();
    for lang in Language::ALL {
        let f = crate::core::lang_files::parse(crate::core::lang_files::source(lang)).unwrap();
        let mut sections = 0;
        for s in &secs {
            let mut n = 0;
            for (k, v) in &s.rows {
                match &v[lang as usize] {
                    None => assert!(
                        f.get(s.name, k).is_none() && f.list(s.name, k).is_none(),
                        "{lang:?} [{}] {k}: unexpected",
                        s.name
                    ),
                    Some(V::T(t)) => {
                        n += 1;
                        assert_eq!(f.get(s.name, k), Some(t.as_str()), "{lang:?} [{}] {k}", s.name)
                    }
                    Some(V::L(l)) => {
                        n += 1;
                        let got = f.list(s.name, k).unwrap_or_else(|| panic!("{lang:?} [{}] {k}", s.name));
                        assert_eq!(got, l.iter().map(String::as_str).collect::<Vec<_>>().as_slice());
                    }
                }
            }
            assert_eq!(f.keys(s.name).count(), n, "{lang:?} [{}]: extra keys", s.name);
            if n > 0 {
                sections += 1;
            }
        }
        assert_eq!(f.sections().count(), sections, "{lang:?}: extra sections");
    }
}
