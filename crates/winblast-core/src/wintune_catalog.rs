//! Windows settings catalog ("wintune"): choices and power values that have no single
//! "optimized" state. Kept apart from the tweak catalog so Easy Mode, Select All and Auto-Tune
//! never change personal preferences.
//!
//! The settings are entries of kind `choice` and `power` in `assets/catalog/settings_*.toml`
//! (format: `crate::catalog`), compiled into the exe for the same reason as the tweaks (F-1).

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::error::{Result, WinBlastError};
use crate::reg_helpers::{decode_hex, validate_registry_mutation_path};
use crate::risk::{
    normalize_reg_value_name, OsRequirement, Reversibility, RiskLevel, RiskValuation,
    SecurityImpact, TweakAction, TweakDefinition,
};

/// Ledger owner prefix of a setting (`setting:<id>`).
pub const LEDGER_PREFIX: &str = "setting:";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Page {
    Update,
    Power,
    Privacy,
    Notify,
    Sound,
    Gaming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Choice,
    Power,
}

/// `Expert` and `Security` settings need a confirm dialog and are skipped by bulk actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingRisk {
    #[default]
    Normal,
    Expert,
    Security,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Restart {
    #[default]
    None,
    Explorer,
    Signout,
    Reboot,
}

/// Inclusive Windows build range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildRange {
    pub min: u32,
    #[serde(default)]
    pub max: Option<u32>,
}

/// What a PC must have for a setting to be offered. Empty = everything.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Requires {
    /// The build must fall in one of these ranges.
    pub builds: Vec<BuildRange>,
    pub editions: Vec<String>,
    pub battery: bool,
    pub lid: bool,
    pub power_button: bool,
    pub sleep_button: bool,
    /// Any sleep state.
    pub sleep: bool,
    /// Classic S3 sleep.
    pub s3: bool,
    /// Hibernation is on.
    pub hibernate: bool,
    pub gpu: Option<String>,
}

/// How one operation is checked and applied.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct OpFlags {
    /// A missing value also counts as this option ("0 or not set").
    pub absent_ok: bool,
    /// Written, but not used to tell which option is active.
    pub write_only: bool,
    /// Ignore this operation when the registry key does not exist; never create the key.
    pub only_if_key_exists: bool,
    /// In an `exclusive` setting: other options neither remove nor check this value.
    pub own_only: bool,
}

/// One operation of an option. Registry keys are written `HKLM\...` or `HKCU\...`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum SettingOp {
    Dword {
        key: String,
        name: String,
        value: u32,
        #[serde(default)]
        flags: OpFlags,
    },
    Text {
        key: String,
        name: String,
        value: String,
        #[serde(default)]
        expand: bool,
        #[serde(default)]
        flags: OpFlags,
    },
    /// UTC time `days` from now (0 = now) as text. Matches any time still ahead, or for 0 any time
    /// that has come, because the exact moment is not part of the choice. With `since` (a value
    /// under the same key) it must also be `days` after that time, give or take a day, so a
    /// shorter pause the user chose in Windows is not taken for this one.
    Time {
        key: String,
        name: String,
        days: u32,
        #[serde(default)]
        since: Option<String>,
        #[serde(default)]
        flags: OpFlags,
    },
    /// Remove the value (a missing value stays missing).
    Absent {
        key: String,
        name: String,
        #[serde(default)]
        flags: OpFlags,
    },
    /// One `entry=value;` pair inside a text value.
    Entry {
        key: String,
        name: String,
        entry: String,
        value: String,
        #[serde(default)]
        flags: OpFlags,
    },
    /// One bare item of a `;` list behind a prefix (`hide:about;home`). Other items stay, and a
    /// list with another prefix belongs to an administrator and is never edited.
    Item {
        key: String,
        name: String,
        prefix: String,
        item: String,
        present: bool,
        #[serde(default)]
        flags: OpFlags,
    },
    /// Bits of a binary value. `template` is the Windows default used when the value is missing.
    Bit {
        key: String,
        name: String,
        byte: usize,
        min_length: usize,
        mask: u8,
        bits: u8,
        #[serde(default)]
        template: Option<String>,
        #[serde(default)]
        flags: OpFlags,
    },
    /// Service start type (2 automatic, 3 manual, 4 disabled). Ignored if not installed.
    Service {
        service: String,
        start: u32,
        #[serde(default)]
        flags: OpFlags,
    },
    /// Bits of a number Windows keeps as text (`Flags`). Other bits stay; `default` stands for a
    /// missing value.
    Flag {
        key: String,
        name: String,
        mask: u32,
        set: bool,
        default: u32,
        #[serde(default)]
        flags: OpFlags,
    },
    /// System Protection of drive C (no registry value; Windows' own command).
    Protection {
        on: bool,
        #[serde(default)]
        flags: OpFlags,
    },
    /// Scheduled task. Ignored if it does not exist.
    Task {
        task: String,
        enabled: bool,
        #[serde(default)]
        flags: OpFlags,
    },
}

impl SettingOp {
    pub fn flags(&self) -> OpFlags {
        match self {
            SettingOp::Dword { flags, .. }
            | SettingOp::Text { flags, .. }
            | SettingOp::Time { flags, .. }
            | SettingOp::Absent { flags, .. }
            | SettingOp::Entry { flags, .. }
            | SettingOp::Item { flags, .. }
            | SettingOp::Bit { flags, .. }
            | SettingOp::Service { flags, .. }
            | SettingOp::Protection { flags, .. }
            | SettingOp::Flag { flags, .. }
            | SettingOp::Task { flags, .. } => *flags,
        }
    }

    /// `(hive, path, value name)` of a registry operation with a valid key.
    pub fn registry(&self) -> Option<(&str, &str, &str)> {
        match self {
            SettingOp::Dword { key, name, .. }
            | SettingOp::Text { key, name, .. }
            | SettingOp::Time { key, name, .. }
            | SettingOp::Absent { key, name, .. }
            | SettingOp::Entry { key, name, .. }
            | SettingOp::Item { key, name, .. }
            | SettingOp::Flag { key, name, .. }
            | SettingOp::Bit { key, name, .. } => {
                let (hive, path) = split_key(key)?;
                Some((hive, path, name.as_str()))
            }
            SettingOp::Service { .. } | SettingOp::Task { .. } | SettingOp::Protection { .. } => None,
        }
    }

    /// Identity of what is changed; equal strings mean the same target.
    fn target(&self) -> String {
        match self {
            SettingOp::Service { service, .. } => format!("svc|{}", service.trim().to_lowercase()),
            SettingOp::Flag { key, name, mask, .. } => format!("{}&{mask}", value_target(key, name)),
            SettingOp::Protection { .. } => "protection|c".into(),
            SettingOp::Task { task, .. } => format!("task|{}", task.trim().to_lowercase()),
            SettingOp::Dword { key, name, .. }
            | SettingOp::Text { key, name, .. }
            | SettingOp::Time { key, name, .. }
            | SettingOp::Absent { key, name, .. } => value_target(key, name),
            SettingOp::Entry { key, name, entry, .. } => {
                format!("{}#{}", value_target(key, name), entry.trim().to_lowercase())
            }
            SettingOp::Item { key, name, prefix, item, .. } => {
                format!("{}#{}", value_target(key, name), format!("{prefix}{item}").to_lowercase())
            }
            SettingOp::Bit { key, name, byte, mask, .. } => {
                format!("{}@{byte}/{mask}", value_target(key, name))
            }
        }
    }

    /// True when the operation may be ignored on a PC that lacks its key, service or task.
    fn conditional(&self) -> bool {
        self.flags().only_if_key_exists
            || matches!(self, SettingOp::Service { .. } | SettingOp::Task { .. })
    }

    /// Required content (`None` = absent) and whether a missing value satisfies it.
    fn constraint(&self) -> (Option<String>, bool) {
        let absent = self.flags().absent_ok;
        match self {
            SettingOp::Dword { value, .. } => (Some(format!("d:{value}")), absent),
            SettingOp::Text { value, expand, .. } => {
                (Some(format!("s{}:{value}", u8::from(*expand))), absent)
            }
            SettingOp::Time { days, since, .. } => {
                let when = match (days, since) {
                    (0, _) => "t:past".to_string(),
                    (d, Some(s)) => format!("t:{s}+{d}"),
                    (_, None) => "t:future".to_string(),
                };
                (Some(when), absent)
            }
            SettingOp::Absent { .. } => (None, true),
            SettingOp::Entry { value, .. } => (Some(format!("e:{value}")), absent),
            SettingOp::Item { present, .. } => (Some(format!("i:{present}")), !present),
            SettingOp::Bit { mask, bits, .. } => (Some(format!("b:{}", bits & mask)), absent),
            SettingOp::Service { start, .. } => (Some(format!("v:{start}")), false),
            SettingOp::Protection { on, .. } => (Some(format!("p:{on}")), false),
            SettingOp::Flag { mask, set, default, .. } => {
                (Some(format!("g:{set}")), (default & mask != 0) == *set)
            }
            SettingOp::Task { enabled, .. } => (Some(format!("t:{enabled}")), false),
        }
    }
}

fn value_target(key: &str, name: &str) -> String {
    format!(
        "reg|{}|{}",
        key.trim().trim_end_matches('\\').to_lowercase(),
        normalize_reg_value_name(name).to_lowercase()
    )
}

/// Split `HKLM\path` / `HKCU\path`. Any other hive is refused.
pub fn split_key(key: &str) -> Option<(&str, &str)> {
    let (hive, path) = key.split_once('\\')?;
    let path = path.trim_end_matches('\\');
    (matches!(hive, "HKLM" | "HKCU") && !path.is_empty()).then_some((hive, path))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingOption {
    pub id: String,
    pub title: String,
    /// Overrides the setting's risk for this option.
    #[serde(default)]
    pub risk: Option<SettingRisk>,
    /// Consequence shown before choosing this option; the setting's warning otherwise.
    #[serde(default)]
    pub warning: Option<String>,
    #[serde(default)]
    pub ops: Vec<SettingOp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerRef {
    pub subgroup: String,
    pub setting: String,
    /// The value is a time in seconds: offer a list of usual times instead of a number.
    #[serde(default)]
    pub time: bool,
    #[serde(default)]
    pub recommended_ac: Option<u32>,
    #[serde(default)]
    pub recommended_dc: Option<u32>,
    /// Further settings of the same subgroup that must hold the same value (P-core variants on
    /// hybrid CPUs). Written together with the main one; skipped where they do not exist.
    #[serde(default)]
    pub also: Vec<String>,
    /// Ids of settings this value must not fall below / rise above.
    #[serde(default)]
    pub at_least: Option<String>,
    #[serde(default)]
    pub at_most: Option<String>,
}

/// A policy value that overrides the setting when present (`*` = any value under the key), or only
/// when it holds a certain number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyRef {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub value: Option<u32>,
}

/// Estimated effect of the recommended value (-3..3), as for tweaks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SettingImpact {
    pub heat: i8,
    pub fan: i8,
    pub speed: i8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingDefinition {
    pub id: String,
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub warning: Option<String>,
    pub page: Page,
    pub group: String,
    pub kind: Kind,
    #[serde(default)]
    pub risk: SettingRisk,
    #[serde(default)]
    pub restart: Restart,
    #[serde(default)]
    pub requires: Requires,
    /// Windows default option, when known.
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub recommended: Option<String>,
    /// Choosing an option also removes every registry value that only other options set.
    #[serde(default)]
    pub exclusive: bool,
    #[serde(default)]
    pub unattend_safe: bool,
    /// Only shown: Windows keeps the real setting elsewhere, so writing the value would not change
    /// it. Needs `open`.
    #[serde(default)]
    pub read_only: bool,
    /// Not changed over Remote Desktop: it could cut the user off.
    #[serde(default)]
    pub local_only: bool,
    /// Windows page where the user can change it (one of `process::WINDOWS_PAGES`).
    #[serde(default)]
    pub open: Option<String>,
    /// Tweak that bundles this setting, if any.
    #[serde(default)]
    pub member_of: Option<String>,
    #[serde(default)]
    pub policies: Vec<PolicyRef>,
    #[serde(default)]
    pub impact: Option<SettingImpact>,
    #[serde(default)]
    pub options: Vec<SettingOption>,
    #[serde(default)]
    pub power: Option<PowerRef>,
}

impl SettingDefinition {
    pub fn ledger_id(&self) -> String {
        format!("{LEDGER_PREFIX}{}", self.id)
    }

    pub fn option(&self, id: &str) -> Option<&SettingOption> {
        self.options.iter().find(|o| o.id == id)
    }

    /// Operations of an option, including the removals an `exclusive` setting implies.
    pub fn effective_ops(&self, option: &SettingOption) -> Vec<SettingOp> {
        let mut out = Vec::new();
        if self.exclusive {
            let mut seen: HashSet<String> = option.ops.iter().map(SettingOp::target).collect();
            for op in self.options.iter().flat_map(|o| &o.ops) {
                if let SettingOp::Dword { key, name, flags, .. }
                | SettingOp::Text { key, name, flags, .. }
                | SettingOp::Time { key, name, flags, .. }
                | SettingOp::Absent { key, name, flags } = op
                {
                    if !flags.own_only && seen.insert(op.target()) {
                        out.push(SettingOp::Absent {
                            key: key.clone(),
                            name: name.clone(),
                            flags: *flags,
                        });
                    }
                }
            }
        }
        out.extend(option.ops.iter().cloned());
        out
    }

    /// Risk of choosing a value.
    pub fn risk_of(&self, v: &SettingValue) -> SettingRisk {
        match v {
            SettingValue::Option(id) => self.option(id).and_then(|o| o.risk).unwrap_or(self.risk),
            SettingValue::Power { .. } => self.risk,
        }
    }

    /// [`SecurityImpact::Weakens`] when the setting or one of its options has risk `security`
    /// (UAC, SmartScreen, execution policy...). Such choices need a confirm dialog and are never
    /// made for the user (bulk actions skip them), as Expert tweaks are never picked for the user.
    pub fn security(&self) -> SecurityImpact {
        let weakens = self.risk == SettingRisk::Security
            || self.options.iter().any(|o| o.risk == Some(SettingRisk::Security));
        if weakens {
            SecurityImpact::Weakens
        } else {
            SecurityImpact::None
        }
    }

    /// Recommended value, if there is one.
    pub fn recommended_value(&self) -> Option<SettingValue> {
        match (&self.recommended, &self.power) {
            (Some(o), _) => Some(SettingValue::Option(o.clone())),
            (None, Some(p)) if p.recommended_ac.is_some() || p.recommended_dc.is_some() => {
                Some(SettingValue::Power { ac: p.recommended_ac, dc: p.recommended_dc })
            }
            _ => None,
        }
    }

    /// Power, graphics and service settings with a recommendation show impact estimates.
    pub fn needs_impact(&self) -> bool {
        let heavy = self.page == Page::Power && self.kind == Kind::Power
            || self.group == "graphics"
            || self.options.iter().flat_map(|o| &o.ops).any(|op| matches!(op, SettingOp::Service { .. }));
        heavy && self.recommended_value().is_some()
    }

    /// Services this setting changes.
    pub fn services(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for op in self.options.iter().flat_map(|o| &o.ops) {
            if let SettingOp::Service { service, .. } = op {
                if !out.contains(&service.as_str()) {
                    out.push(service.as_str());
                }
            }
        }
        out
    }

    /// True when any option touches the per-user hive.
    pub fn touches_hkcu(&self) -> bool {
        self.options
            .iter()
            .flat_map(|o| &o.ops)
            .any(|op| op.registry().is_some_and(|(h, _, _)| h == "HKCU"))
    }

    /// Structural problems of this definition (empty = valid).
    pub fn problems(&self) -> Vec<String> {
        let mut p = Vec::new();
        let id_ok = |s: &str| {
            !s.is_empty()
                && s.len() <= 64
                && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        };
        if !id_ok(&self.id) {
            p.push(format!("invalid id '{}'", self.id));
        }
        if self.title.trim().is_empty() || self.text.trim().is_empty() {
            p.push("title and text are required".into());
        }
        if self.risk != SettingRisk::Normal
            && self.warning.as_deref().is_none_or(|w| w.trim().is_empty())
        {
            p.push("expert and security settings need a warning".into());
        }
        if self.needs_impact() != self.impact.is_some() {
            p.push("impact estimates belong to power, graphics and service settings with a recommendation".into());
        }
        if self.impact.is_some_and(|i| [i.heat, i.fan, i.speed].iter().any(|v| !(-3..=3).contains(v))) {
            p.push("impact estimates go from -3 to 3".into());
        }
        if self.open.as_deref().is_some_and(|o| !crate::process::WINDOWS_PAGES.contains(&o)) {
            p.push("unknown Windows page".into());
        }
        if self.read_only
            && (self.open.is_none()
                || self.recommended.is_some()
                || self.unattend_safe
                || self.kind != Kind::Choice)
        {
            p.push("a read-only setting is a choice with a Windows page and no recommendation".into());
        }
        for r in &self.requires.builds {
            if r.max.is_some_and(|m| m < r.min) {
                p.push(format!("empty build range starting at {}", r.min));
            }
        }
        for pol in &self.policies {
            if split_key(&pol.key).is_none() {
                p.push(format!("invalid policy key '{}'", pol.key));
            }
        }
        match self.kind {
            Kind::Power => {
                if !self.options.is_empty() || self.default.is_some() || self.recommended.is_some()
                {
                    p.push("a power setting has no options".into());
                }
                match &self.power {
                    None => p.push("power GUIDs missing".into()),
                    Some(r) => {
                        for g in [&r.subgroup, &r.setting].into_iter().chain(&r.also) {
                            if crate::model::parse_guid(g).is_err() {
                                p.push(format!("invalid GUID '{g}'"));
                            }
                        }
                    }
                }
            }
            Kind::Choice => {
                if self.power.is_some() {
                    p.push("a choice setting has no power GUIDs".into());
                }
                if self.options.len() < 2 {
                    p.push("a choice needs at least two options".into());
                }
                let mut ids = HashSet::new();
                for o in &self.options {
                    if !id_ok(&o.id) || !ids.insert(o.id.as_str()) {
                        p.push(format!("invalid or duplicate option id '{}'", o.id));
                    }
                    if o.title.trim().is_empty() {
                        p.push(format!("option '{}' has no title", o.id));
                    }
                    let risk = o.risk.unwrap_or(self.risk);
                    let warned = o.warning.as_ref().or(self.warning.as_ref());
                    if risk != SettingRisk::Normal && warned.is_none_or(|w| w.trim().is_empty()) {
                        p.push(format!("option '{}' needs a warning", o.id));
                    }
                    self.check_ops(o, &mut p);
                }
                for (what, v) in [("default", &self.default), ("recommended", &self.recommended)] {
                    if v.as_deref().is_some_and(|v| self.option(v).is_none()) {
                        p.push(format!("{what} is not one of the options"));
                    }
                }
                for (i, a) in self.options.iter().enumerate() {
                    for b in &self.options[i + 1..] {
                        if !self.distinguishable(a, b) {
                            p.push(format!(
                                "options '{}' and '{}' can match the same state",
                                a.id, b.id
                            ));
                        }
                    }
                }
            }
        }
        p
    }

    fn check_ops(&self, o: &SettingOption, p: &mut Vec<String>) {
        let ops = self.effective_ops(o);
        if ops.iter().all(|op| op.flags().write_only) {
            p.push(format!("option '{}' cannot be read back", o.id));
        }
        let mut seen = HashSet::new();
        for op in &ops {
            if !seen.insert(op.target()) {
                p.push(format!("option '{}' changes {} twice", o.id, op.target()));
            }
            match op {
                SettingOp::Service { service, start, .. } => {
                    if !matches!(start, 2..=4) {
                        p.push(format!("service '{service}' has start type {start}"));
                    }
                    if crate::model::is_protected_core_service(service) {
                        p.push(format!("service '{service}' is protected"));
                    }
                }
                SettingOp::Protection { .. } => {}
                SettingOp::Task { task, .. } => {
                    if !task.starts_with('\\') {
                        p.push(format!("task path '{task}' must start with a backslash"));
                    }
                }
                _ => match op.registry() {
                    None => p.push(format!("option '{}' uses an invalid registry key", o.id)),
                    Some(_) if self.read_only => {}
                    Some((hive, path, _)) => {
                        if let Err(e) = validate_registry_mutation_path(hive, path, false) {
                            p.push(e.to_string());
                        }
                    }
                },
            }
            if let SettingOp::Item { prefix, item, .. } = op {
                let plain = |s: &str| !s.is_empty() && !s.contains([';', ' ', '#', '|']);
                if !prefix.ends_with(':') || !plain(prefix) || !plain(item) || item.contains(':') {
                    p.push(format!("option '{}' has an invalid list item", o.id));
                }
            }
            if let SettingOp::Bit { byte, min_length, mask, bits, template, .. } = op {
                if *mask == 0 || bits & !mask != 0 || byte >= min_length {
                    p.push(format!("option '{}' has an invalid bit range", o.id));
                }
                if template
                    .as_deref()
                    .is_some_and(|t| decode_hex(t).map_or(true, |b| b.len() < *min_length))
                {
                    p.push(format!("option '{}' has an invalid template", o.id));
                }
            }
        }
    }

    /// No state of the PC may satisfy both options, with or without the conditional operations.
    fn distinguishable(&self, a: &SettingOption, b: &SettingOption) -> bool {
        let readable = |o: &SettingOption| -> Vec<SettingOp> {
            self.effective_ops(o)
                .into_iter()
                .filter(|op| !op.flags().write_only)
                .collect()
        };
        let (a, b) = (readable(a), readable(b));
        let disjoint = |skip_conditional: bool| {
            let usable = |op: &&SettingOp| !(skip_conditional && op.conditional());
            a.iter().filter(usable).any(|x| {
                let (xv, x_absent) = x.constraint();
                b.iter().filter(usable).filter(|y| y.target() == x.target()).any(|y| {
                    let (yv, y_absent) = y.constraint();
                    !(xv.is_some() && xv == yv) && !(x_absent && y_absent)
                })
            })
        };
        let all_conditional = a.iter().chain(&b).all(SettingOp::conditional);
        disjoint(false) && (all_conditional || disjoint(true))
    }

    /// Definition used to feed the tweak engine (ledger, undo, setup file).
    pub fn synthetic_tweak(&self, actions: Vec<TweakAction>) -> TweakDefinition {
        TweakDefinition {
            id: self.ledger_id(),
            title: self.title.clone(),
            category: "Windows settings".into(),
            description: self.text.clone(),
            easy_mode_included: false,
            os_req: OsRequirement {
                min_build: 0,
                max_build: None,
                editions: self.requires.editions.clone(),
            },
            valuation: RiskValuation {
                stability_risk: RiskLevel::Safe,
                performance_gain: 0,
                privacy_gain: 0,
                reversibility: match self.restart {
                    Restart::Reboot => Reversibility::RequiresReboot,
                    Restart::Signout => Reversibility::RequiresLogoff,
                    Restart::None | Restart::Explorer => Reversibility::Instant,
                },
                broken_features: Vec::new(),
                security: Default::default(),
            },
            actions,
            gpu_vendor: self.requires.gpu.clone(),
            sub_category: None,
            unattend_safe: self.unattend_safe,
            source_attribution: None,
            fallbacks: Vec::new(),
            prerequisites: Vec::new(),
            conflicts_with: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingFile {
    settings: Vec<SettingDefinition>,
}

/// Problems of a set of settings, as `(setting id, problem)`: each definition's own problems,
/// duplicate ids and `at_least` / `at_most` naming no power setting. Empty = valid.
pub fn setting_problems(all: &[SettingDefinition]) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    let mut problems = Vec::new();
    for s in all {
        for other in s.power.iter().flat_map(|p| [&p.at_least, &p.at_most]).flatten() {
            if !all.iter().any(|o| &o.id == other && o.kind == Kind::Power) {
                problems.push((s.id.clone(), format!("unknown setting '{other}'")));
            }
        }
        if !seen.insert(s.id.as_str()) {
            problems.push((s.id.clone(), "duplicate id".into()));
        }
        problems.extend(s.problems().into_iter().map(|p| (s.id.clone(), p)));
    }
    problems
}

/// Parse and validate settings written in the 1.x form (`[[settings]]` tables, the fields of
/// [`SettingDefinition`]). The built-in catalog uses the 2.0 form (`crate::catalog`); this form
/// is kept for tests and for the 1.x copies in `tests/fixtures/catalog_1x`. Any problem rejects
/// the whole text.
pub fn parse_catalog(texts: &[&str]) -> Result<Vec<SettingDefinition>> {
    let mut all = Vec::new();
    for t in texts {
        all.extend(toml::from_str::<SettingFile>(t)?.settings);
    }
    let problems: Vec<String> =
        setting_problems(&all).into_iter().map(|(id, p)| format!("{id}: {p}")).collect();
    if problems.is_empty() {
        Ok(all)
    } else {
        Err(WinBlastError::invalid_input(problems.join("; ")))
    }
}

/// The compiled-in settings catalog (`assets/catalog/settings_*.toml`). An invalid catalog is
/// empty (and fails the tests).
pub fn catalog() -> &'static [SettingDefinition] {
    &crate::catalog::embedded().settings
}

pub fn find(id: &str) -> Option<&'static SettingDefinition> {
    catalog().iter().find(|s| s.id == id)
}

/// Title of a `setting:<id>` ledger owner; `None` when it is not a setting. A setting that a
/// newer catalog no longer has keeps its id as the title.
pub fn ledger_title(owner: &str) -> Option<&str> {
    let id = owner.strip_prefix(LEDGER_PREFIX)?;
    Some(find(id).map_or(id, |s| s.title.as_str()))
}

/// Value of a setting: an option, or plugged-in / on-battery power values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingValue {
    Option(String),
    Power {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ac: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dc: Option<u32>,
    },
}

pub type SettingValues = BTreeMap<String, SettingValue>;

/// Split imported values into those this version knows and those it does not. A known setting
/// with an unknown option or the wrong kind of value counts as unknown, and so does a read-only one.
pub fn split_known(
    catalog: &[SettingDefinition],
    values: &SettingValues,
) -> (SettingValues, SettingValues) {
    values.clone().into_iter().partition(|(id, v)| {
        catalog.iter().find(|s| &s.id == id && !s.read_only).is_some_and(|s| match v {
            SettingValue::Option(o) => s.kind == Kind::Choice && s.option(o).is_some(),
            SettingValue::Power { ac, dc } => {
                s.kind == Kind::Power && (ac.is_some() || dc.is_some())
            }
        })
    })
}
