//! Catalog 2.0: one file format for the tweaks and the Windows settings.
//!
//! Every file in `assets/catalog/` is a list of `[[entry]]` tables. An entry is a `toggle` (a
//! tweak: actions with an optimized and a Windows default value), a `choice` (a Windows setting
//! with options) or a `power` setting (a power plan value). All entries share `id`, `kind`,
//! `title`, `description`, `source`, `tested_on`, `security` and `unattend_safe`; the other fields
//! belong to one kind, and a field of the wrong kind or an unknown field rejects the file.
//!
//! The loader maps entries onto the types the program uses, [`TweakDefinition`] and
//! [`SettingDefinition`], so the scanner, executor, undo history and window are unchanged. `source`
//! and `tested_on` are kept beside them ([`facts`]). The catalog is compiled into the exe (F-1);
//! `cargo build` checks the TOML syntax of every file, and the catalog tests check the rest.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::i18n::Language;
use crate::risk::{
    OsRequirement, Reversibility, RiskLevel, RiskValuation, SecurityImpact, TweakAction,
    TweakDefinition,
};
use crate::wintune_catalog::{
    setting_problems, Kind, Page, PolicyRef, PowerRef, Requires, Restart, SettingDefinition,
    SettingImpact, SettingOption, SettingRisk,
};

/// `default` of a choice whose Windows default is not known. The Windows default of every choice
/// is written out: an option id, or this.
pub const UNKNOWN_DEFAULT: &str = "unknown";

/// The catalog files compiled into the exe, in load order (tweaks first, then settings).
pub const EMBEDDED: &[(&str, &str)] = &[
    ("bloatware_appx.toml", include_str!("../../../assets/catalog/bloatware_appx.toml")),
    ("hardware_tuning.toml", include_str!("../../../assets/catalog/hardware_tuning.toml")),
    ("os_settings.toml", include_str!("../../../assets/catalog/os_settings.toml")),
    ("privacy.toml", include_str!("../../../assets/catalog/privacy.toml")),
    ("registry_lag.toml", include_str!("../../../assets/catalog/registry_lag.toml")),
    ("telemetry_apps.toml", include_str!("../../../assets/catalog/telemetry_apps.toml")),
    ("telemetry_os.toml", include_str!("../../../assets/catalog/telemetry_os.toml")),
    ("ai_privacy_ext.toml", include_str!("../../../assets/catalog/ai_privacy_ext.toml")),
    ("perf_power_ext.toml", include_str!("../../../assets/catalog/perf_power_ext.toml")),
    ("ux_customization.toml", include_str!("../../../assets/catalog/ux_customization.toml")),
    ("system_deep_opt.toml", include_str!("../../../assets/catalog/system_deep_opt.toml")),
    ("gaming_latency_ultra.toml", include_str!("../../../assets/catalog/gaming_latency_ultra.toml")),
    ("settings_update.toml", include_str!("../../../assets/catalog/settings_update.toml")),
    ("settings_power.toml", include_str!("../../../assets/catalog/settings_power.toml")),
    ("settings_privacy.toml", include_str!("../../../assets/catalog/settings_privacy.toml")),
    ("settings_notify.toml", include_str!("../../../assets/catalog/settings_notify.toml")),
    ("settings_sound.toml", include_str!("../../../assets/catalog/settings_sound.toml")),
    ("settings_gaming.toml", include_str!("../../../assets/catalog/settings_gaming.toml")),
    ("settings_members.toml", include_str!("../../../assets/catalog/settings_members.toml")),
];

/// What an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    /// A tweak: on (optimized values) or off (Windows defaults).
    Toggle,
    /// A Windows setting with two or more options.
    Choice,
    /// A power plan value (plugged in / on battery).
    Power,
}

/// Ratings of a toggle. `security` is a field of the entry itself, shared with settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToggleValuation {
    stability_risk: RiskLevel,
    performance_gain: u8,
    privacy_gain: u8,
    reversibility: Reversibility,
    broken_features: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEntry {
    id: toml::Spanned<String>,
    kind: EntryKind,
    /// Where the entry's keys and values are documented (URL, ADMX file, document in `docs/`).
    source: Vec<String>,
    /// Windows builds on which apply, check and undo were run on a real Windows.
    tested_on: Vec<u32>,
    security: SecurityImpact,
    title: String,
    description: String,
    #[serde(default)]
    unattend_safe: bool,
    // toggle
    category: Option<String>,
    sub_category: Option<String>,
    easy_mode_included: Option<bool>,
    gpu_vendor: Option<String>,
    source_attribution: Option<String>,
    os_req: Option<OsRequirement>,
    valuation: Option<ToggleValuation>,
    actions: Option<Vec<TweakAction>>,
    fallbacks: Option<Vec<Vec<TweakAction>>>,
    prerequisites: Option<Vec<String>>,
    conflicts_with: Option<Vec<String>>,
    // choice and power
    warning: Option<String>,
    page: Option<Page>,
    group: Option<String>,
    risk: Option<SettingRisk>,
    restart: Option<Restart>,
    requires: Option<Requires>,
    default: Option<String>,
    recommended: Option<String>,
    exclusive: Option<bool>,
    read_only: Option<bool>,
    local_only: Option<bool>,
    open: Option<String>,
    member_of: Option<String>,
    policies: Option<Vec<PolicyRef>>,
    impact: Option<SettingImpact>,
    options: Option<Vec<SettingOption>>,
    power: Option<PowerRef>,
}

impl RawEntry {
    /// Names of the toggle-only fields that are set.
    fn toggle_fields(&self) -> Vec<&'static str> {
        [
            ("category", self.category.is_some()),
            ("sub_category", self.sub_category.is_some()),
            ("easy_mode_included", self.easy_mode_included.is_some()),
            ("gpu_vendor", self.gpu_vendor.is_some()),
            ("source_attribution", self.source_attribution.is_some()),
            ("os_req", self.os_req.is_some()),
            ("valuation", self.valuation.is_some()),
            ("actions", self.actions.is_some()),
            ("fallbacks", self.fallbacks.is_some()),
            ("prerequisites", self.prerequisites.is_some()),
            ("conflicts_with", self.conflicts_with.is_some()),
        ]
        .into_iter()
        .filter_map(|(n, set)| set.then_some(n))
        .collect()
    }

    /// Names of the setting-only fields that are set.
    fn setting_fields(&self) -> Vec<&'static str> {
        [
            ("warning", self.warning.is_some()),
            ("page", self.page.is_some()),
            ("group", self.group.is_some()),
            ("risk", self.risk.is_some()),
            ("restart", self.restart.is_some()),
            ("requires", self.requires.is_some()),
            ("default", self.default.is_some()),
            ("recommended", self.recommended.is_some()),
            ("exclusive", self.exclusive.is_some()),
            ("read_only", self.read_only.is_some()),
            ("local_only", self.local_only.is_some()),
            ("open", self.open.is_some()),
            ("member_of", self.member_of.is_some()),
            ("policies", self.policies.is_some()),
            ("impact", self.impact.is_some()),
            ("options", self.options.is_some()),
            ("power", self.power.is_some()),
        ]
        .into_iter()
        .filter_map(|(n, set)| set.then_some(n))
        .collect()
    }

    fn into_tweak(self) -> Result<TweakDefinition, String> {
        let wrong = self.setting_fields();
        if !wrong.is_empty() {
            return Err(format!("a toggle has no {}", wrong.join(", ")));
        }
        let missing = |f: &str| format!("a toggle needs `{f}`");
        let v = self.valuation.ok_or_else(|| missing("valuation"))?;
        Ok(TweakDefinition {
            id: self.id.into_inner(),
            title: self.title,
            category: self.category.ok_or_else(|| missing("category"))?,
            description: self.description,
            easy_mode_included: self.easy_mode_included.ok_or_else(|| missing("easy_mode_included"))?,
            os_req: self.os_req.ok_or_else(|| missing("os_req"))?,
            valuation: RiskValuation {
                stability_risk: v.stability_risk,
                performance_gain: v.performance_gain,
                privacy_gain: v.privacy_gain,
                reversibility: v.reversibility,
                broken_features: v.broken_features,
                security: self.security,
            },
            actions: self.actions.ok_or_else(|| missing("actions"))?,
            gpu_vendor: self.gpu_vendor,
            sub_category: self.sub_category,
            unattend_safe: self.unattend_safe,
            source_attribution: self.source_attribution,
            fallbacks: self.fallbacks.unwrap_or_default(),
            prerequisites: self.prerequisites.unwrap_or_default(),
            conflicts_with: self.conflicts_with.unwrap_or_default(),
        })
    }

    fn into_setting(self) -> Result<SettingDefinition, String> {
        let wrong = self.toggle_fields();
        if !wrong.is_empty() {
            return Err(format!("a setting has no {}", wrong.join(", ")));
        }
        let kind = match self.kind {
            EntryKind::Choice => Kind::Choice,
            _ => Kind::Power,
        };
        let default = match (kind, self.default) {
            (Kind::Choice, None) => {
                return Err(format!(
                    "a choice needs `default`: the option Windows uses, or \"{UNKNOWN_DEFAULT}\""
                ))
            }
            (Kind::Choice, Some(d)) if d == UNKNOWN_DEFAULT => None,
            (Kind::Power, Some(_)) => {
                return Err("a power setting has no `default`: Windows reports it".into())
            }
            (_, d) => d,
        };
        let missing = |f: &str| format!("a setting needs `{f}`");
        let def = SettingDefinition {
            id: self.id.into_inner(),
            title: self.title,
            text: self.description,
            warning: self.warning,
            page: self.page.ok_or_else(|| missing("page"))?,
            group: self.group.ok_or_else(|| missing("group"))?,
            kind,
            risk: self.risk.unwrap_or_default(),
            restart: self.restart.unwrap_or_default(),
            requires: self.requires.unwrap_or_default(),
            default,
            recommended: self.recommended,
            exclusive: self.exclusive.unwrap_or(false),
            unattend_safe: self.unattend_safe,
            read_only: self.read_only.unwrap_or(false),
            local_only: self.local_only.unwrap_or(false),
            open: self.open,
            member_of: self.member_of,
            policies: self.policies.unwrap_or_default(),
            impact: self.impact,
            options: self.options.unwrap_or_default(),
            power: self.power,
        };
        if def.security() != self.security {
            return Err(format!(
                "security must be \"{:?}\": it is \"Weakens\" exactly when the setting or one of its options has risk = \"security\"",
                def.security()
            ));
        }
        Ok(def)
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    #[serde(default)]
    entry: Vec<RawEntry>,
}

/// Documentation and test record of an entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryFacts {
    /// Where the entry is documented. Empty: no source is named yet.
    pub source: Vec<String>,
    /// Windows builds on which apply, check and undo were run on a real Windows. Empty: only the
    /// sandbox tests have run it.
    pub tested_on: Vec<u32>,
}

/// A parsed catalog.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub tweaks: Vec<TweakDefinition>,
    pub settings: Vec<SettingDefinition>,
    /// By entry id (tweak and setting ids share one name space).
    pub facts: HashMap<String, EntryFacts>,
}

/// A problem in a catalog file, with the line it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogError {
    pub file: String,
    /// 1-based; 0 when the problem has no place in the file.
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "assets/catalog/{}:{}: {}", self.file, self.line, self.message)
    }
}

fn line_of(text: &str, offset: usize) -> usize {
    text.get(..offset).unwrap_or(text).matches('\n').count() + 1
}

fn check_facts(source: &[String], tested_on: &[u32]) -> Option<String> {
    let mut seen = HashSet::new();
    for s in source {
        let plain = s.trim() == s && !s.is_empty();
        let kind_ok = s.starts_with("https://")
            || s.ends_with(".admx")
            || (s.starts_with("docs/") && s.ends_with(".md"));
        if !plain || !kind_ok {
            return Some(format!(
                "source \"{s}\" is not an https:// link, an .admx file or a docs/*.md document"
            ));
        }
        if !seen.insert(s) {
            return Some(format!("source \"{s}\" is listed twice"));
        }
    }
    if tested_on.iter().any(|b| *b < 10240) || tested_on.windows(2).any(|w| w[0] >= w[1]) {
        return Some("tested_on lists Windows builds (10240 or later), each once, in rising order".into());
    }
    None
}

/// Parse catalog files (`(file name, text)`). Every problem of every file is returned, each with
/// its file and line.
pub fn parse(files: &[(&str, &str)]) -> std::result::Result<Catalog, Vec<CatalogError>> {
    let mut errors = Vec::new();
    let mut out = Catalog::default();
    // entry id -> (file, line), for problems found after mapping
    let mut place: HashMap<String, (String, usize)> = HashMap::new();
    for (file, text) in files {
        let raw: RawFile = match toml::from_str(text) {
            Ok(r) => r,
            Err(e) => {
                errors.push(CatalogError {
                    file: file.to_string(),
                    line: e.span().map_or(0, |s| line_of(text, s.start)),
                    message: e.message().trim().to_string(),
                });
                continue;
            }
        };
        for entry in raw.entry {
            let line = line_of(text, entry.id.span().start);
            let id = entry.id.get_ref().clone();
            let err = |message: String| CatalogError { file: file.to_string(), line, message: format!("{id}: {message}") };
            if place.insert(id.clone(), (file.to_string(), line)).is_some() {
                errors.push(err("the id is used twice".into()));
                continue;
            }
            if let Some(p) = check_facts(&entry.source, &entry.tested_on) {
                errors.push(err(p));
            }
            let facts = EntryFacts { source: entry.source.clone(), tested_on: entry.tested_on.clone() };
            let mapped = match entry.kind {
                EntryKind::Toggle => entry.into_tweak().map(|t| out.tweaks.push(t)),
                EntryKind::Choice | EntryKind::Power => entry.into_setting().map(|s| out.settings.push(s)),
            };
            match mapped {
                Ok(()) => {
                    out.facts.insert(id, facts);
                }
                Err(m) => errors.push(err(m)),
            }
        }
    }
    for (id, problem) in setting_problems(&out.settings) {
        let (file, line) = place.get(&id).cloned().unwrap_or_default();
        errors.push(CatalogError { file, line, message: format!("{id}: {problem}") });
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

/// The catalog compiled into the exe. An invalid catalog is empty (and fails the build's tests).
pub fn embedded() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| {
        parse(EMBEDDED).unwrap_or_else(|errors| {
            for e in &errors {
                tracing::error!("catalog rejected: {e}");
            }
            Catalog::default()
        })
    })
}

/// Source and test record of a tweak or setting of the built-in catalog.
pub fn facts(id: &str) -> Option<&'static EntryFacts> {
    embedded().facts.get(id)
}

/// "Not tested on a real Windows yet", or the builds it was tested on.
pub fn tested_text(lang: Language, id: &str) -> String {
    match facts(id) {
        Some(f) if !f.tested_on.is_empty() => {
            let builds: Vec<String> = f.tested_on.iter().map(u32::to_string).collect();
            crate::extra_i18n::trf(lang, "CatalogTestedOn", &[&builds.join(", ")])
        }
        _ => crate::extra_i18n::trf(lang, "CatalogNotTested", &[]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOGGLE: &str = r#"
[[entry]]
id = "x"
kind = "toggle"
source = ["docs/winhance-parity-plan.md"]
tested_on = []
security = "None"
title = "X"
description = "X"
category = "Privacy"
easy_mode_included = false
[entry.os_req]
min_build = 19041
editions = []
[entry.valuation]
stability_risk = "Safe"
performance_gain = 1
privacy_gain = 1
reversibility = "Instant"
broken_features = []
[[entry.actions]]
type = "RegistryDword"
hive = "HKCU"
path = "Software\\X"
name = "Y"
optimized_value = 1
default_value = 0
"#;

    fn errors(text: &str) -> Vec<CatalogError> {
        parse(&[("t.toml", text)]).expect_err("rejected")
    }

    #[test]
    fn a_toggle_maps_onto_a_tweak() {
        let c = parse(&[("t.toml", TOGGLE)]).expect("valid");
        assert_eq!(c.tweaks.len(), 1);
        assert_eq!(c.tweaks[0].valuation.security, SecurityImpact::None);
        assert_eq!(c.facts["x"].source, ["docs/winhance-parity-plan.md"]);
        let weak = TOGGLE.replace("security = \"None\"", "security = \"Weakens\"");
        assert!(parse(&[("t.toml", &weak)]).unwrap().tweaks[0].is_expert());
    }

    #[test]
    fn a_broken_file_names_the_file_and_line() {
        let bad = TOGGLE.replace("performance_gain = 1", "performance_gain = ");
        let e = errors(&bad);
        assert_eq!(e.len(), 1);
        assert_eq!((e[0].file.as_str(), e[0].line), ("t.toml", 17), "{}", e[0]);
        assert!(e[0].to_string().starts_with("assets/catalog/t.toml:17: "), "{}", e[0]);
    }

    #[test]
    fn unknown_and_misplaced_fields_are_refused() {
        for (from, to, line) in [
            ("easy_mode_included = false", "easy_mode_included = false\nsource_link = \"x\"", 0),
            ("broken_features = []", "broken_features = []\nsecurity = \"None\"", 0),
            ("min_build = 19041", "min_build = 19041\nmin_bulid = 1", 0),
            ("default_value = 0", "default_value = 0\ndefualt = 1", 0),
            ("category = \"Privacy\"", "category = \"Privacy\"\npage = \"privacy\"", 3),
            ("tested_on = []\n", "", 0),
            ("source = [\"docs/winhance-parity-plan.md\"]\n", "", 0),
        ] {
            let bad = TOGGLE.replacen(from, to, 1);
            let e = errors(&bad);
            assert_eq!(e.len(), 1, "{to}: {e:?}");
            assert!(e[0].line > 0, "{to}: no line in {}", e[0]);
            if line > 0 {
                assert_eq!(e[0].line, line, "{}", e[0]);
                assert!(e[0].message.contains("a toggle has no page"), "{}", e[0]);
            }
        }
    }

    #[test]
    fn sources_and_test_records_are_checked() {
        for (to, what) in [
            ("source = [\"made up\"]", "not an https:// link"),
            ("source = [\"WindowsUpdate.admx\", \"WindowsUpdate.admx\"]", "listed twice"),
        ] {
            let bad = TOGGLE.replace("source = [\"docs/winhance-parity-plan.md\"]", to);
            assert!(errors(&bad)[0].message.contains(what), "{to}");
        }
        for tested in ["[26100, 22631]", "[100]", "[26100, 26100]"] {
            let bad = TOGGLE.replace("tested_on = []", &format!("tested_on = {tested}"));
            assert!(errors(&bad)[0].message.contains("tested_on"), "{tested}");
        }
        let ok = TOGGLE.replace("tested_on = []", "tested_on = [19045, 26100]");
        assert_eq!(parse(&[("t.toml", &ok)]).unwrap().facts["x"].tested_on, [19045, 26100]);
    }

    const CHOICE: &str = r#"
[[entry]]
id = "c"
kind = "choice"
default = "on"
source = []
tested_on = []
security = "None"
title = "C"
description = "C"
page = "privacy"
group = "g"

[[entry.options]]
id = "on"
title = "On"
[[entry.options.ops]]
type = "dword"
key = 'HKCU\Software\X'
name = "V"
value = 1

[[entry.options]]
id = "off"
title = "Off"
[[entry.options.ops]]
type = "dword"
key = 'HKCU\Software\X'
name = "V"
value = 0
"#;

    #[test]
    fn a_choice_maps_onto_a_setting_with_an_explicit_default() {
        let c = parse(&[("c.toml", CHOICE)]).expect("valid");
        assert_eq!(c.settings[0].default.as_deref(), Some("on"));
        assert_eq!(c.settings[0].text, "C");
        let unknown = CHOICE.replace("default = \"on\"", "default = \"unknown\"");
        assert_eq!(parse(&[("c.toml", &unknown)]).unwrap().settings[0].default, None);
        let none = CHOICE.replace("default = \"on\"\n", "");
        assert!(errors(&none)[0].message.contains("needs `default`"));
        let wrong = CHOICE.replace("default = \"on\"", "default = \"maybe\"");
        let e = errors(&wrong);
        assert!(e[0].message.contains("default is not one of the options"), "{}", e[0]);
        assert_eq!(e[0].line, 3, "setting problems point at the entry");
    }

    #[test]
    fn a_setting_that_weakens_protection_says_so() {
        let security = CHOICE.replace("title = \"Off\"", "title = \"Off\"\nrisk = \"security\"\nwarning = \"w\"");
        assert!(errors(&security)[0].message.contains("security must be \"Weakens\""));
        let marked = security.replace("security = \"None\"", "security = \"Weakens\"");
        let c = parse(&[("c.toml", &marked)]).expect("valid");
        assert_eq!(c.settings[0].security(), SecurityImpact::Weakens);
        let falsely = CHOICE.replace("security = \"None\"", "security = \"Weakens\"");
        assert!(errors(&falsely)[0].message.contains("security must be \"None\""));
    }

    #[test]
    fn ids_are_unique_across_files() {
        let e = parse(&[("a.toml", TOGGLE), ("b.toml", TOGGLE)]).expect_err("rejected");
        assert_eq!(e.len(), 1);
        assert_eq!((e[0].file.as_str(), e[0].line), ("b.toml", 3));
        assert!(e[0].message.contains("used twice"));
    }
}
