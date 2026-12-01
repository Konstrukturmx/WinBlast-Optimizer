//! Reads the live state of Windows settings (`wintune`). A state that matches no option is
//! reported as `Custom`; a value that cannot be read is never guessed.

use serde::{Deserialize, Serialize};

use crate::core::backend::{is_unsupported_power_guid_error, SystemBackend};
use crate::core::reg_helpers::{decode_hex, is_list_of, read_composite_entry, RegRawSnapshot};
use crate::core::risk::is_edition_allowed;
use crate::core::wintune_catalog::{split_key, Kind, SettingDefinition, SettingOp, SettingValue};

/// Live state of a setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettingState {
    /// Exactly one option matches.
    Option(String),
    /// Readable, but matches no option.
    Custom,
    /// None of the values exists, and it is not known what Windows does then.
    NotSet,
    /// Plugged-in / on-battery values of the active plan; `None` = that side cannot be read.
    Power { ac: Option<u32>, dc: Option<u32> },
    /// Cannot be read (access denied or a failing API).
    Unreadable(String),
    /// This PC does not have it.
    NotApplicable(NotApplicable),
}

impl SettingState {
    /// The value that would restore this state; `None` when there is none to name.
    pub fn value(&self) -> Option<SettingValue> {
        match self {
            SettingState::Option(o) => Some(SettingValue::Option(o.clone())),
            SettingState::Power { ac, dc } if ac.is_some() || dc.is_some() => {
                Some(SettingValue::Power { ac: *ac, dc: *dc })
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotApplicable {
    Build,
    Edition,
    NoBattery,
    NoLid,
    NoButton,
    NoSleep,
    NoHibernation,
    Gpu,
    /// The key, service, task or power setting does not exist here.
    Missing,
}

/// Why a setting may not be changed right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blocked {
    /// A policy value overrides it (`HKLM\...\Name`).
    ManagedByPolicy(String),
    /// WinBlast runs as another user, so per-user settings would go to the wrong account.
    OtherUser,
    /// Changing it over Remote Desktop could cut the user off.
    RemoteSession,
    /// The active cooling mode sets this value (found by the engine from the undo history).
    CoolingMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingScan {
    pub id: String,
    pub state: SettingState,
    pub blocked: Option<Blocked>,
}

/// Result of comparing one operation with the live system.
#[derive(Debug, Clone, PartialEq, Eq)]
enum OpMatch {
    Yes,
    No,
    /// The key, service or task is not present on this PC.
    Missing,
    Denied(String),
}

/// True when a missing value already means this operation ("0 or not set"): nothing to write.
pub(crate) fn absent_is_enough(op: &SettingOp, backend: &dyn SystemBackend) -> bool {
    op.flags().absent_ok && value_absent(op, backend)
}

/// The text a `Flag` operation would write, from the live value. `None` = not a number.
pub(crate) fn flag_text(op: &SettingOp, backend: &dyn SystemBackend) -> Option<String> {
    let SettingOp::Flag { mask, set, default, .. } = op else { return None };
    let (hive, path, name) = op.registry()?;
    let now = match backend.reg_get_raw(hive, path, name) {
        Some(raw) => raw_dword(&raw)?,
        None => *default,
    };
    Some(if *set { now | mask } else { now & !mask }.to_string())
}

/// True when the operation's key, service or task exists here (other operations always apply).
pub(crate) fn op_present(op: &SettingOp, backend: &dyn SystemBackend) -> bool {
    match op {
        SettingOp::Service { service, .. } => backend.get_service_start_type(service).is_some(),
        SettingOp::Task { task, .. } => backend.get_task_enabled(task).is_some(),
        SettingOp::Protection { .. } => backend.system_protection().is_some(),
        _ if op.flags().only_if_key_exists => op
            .registry()
            .is_some_and(|(hive, path, _)| super::key_present(backend, hive, path, None)),
        _ => true,
    }
}

fn raw_text(raw: &RegRawSnapshot) -> Option<String> {
    if !matches!(raw.reg_type, 1 | 2) {
        return None;
    }
    let bytes = decode_hex(&raw.hex_bytes).ok()?;
    let units: Vec<u16> =
        bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    Some(String::from_utf16(&units).ok()?.trim_end_matches('\0').to_string())
}

fn raw_time(raw: &RegRawSnapshot) -> Option<chrono::DateTime<chrono::Utc>> {
    let t = raw_text(raw)?;
    Some(chrono::DateTime::parse_from_rfc3339(t.trim()).ok()?.with_timezone(&chrono::Utc))
}

fn raw_dword(raw: &RegRawSnapshot) -> Option<u32> {
    match raw.reg_type {
        4 => {
            let b = decode_hex(&raw.hex_bytes).ok()?;
            Some(u32::from_le_bytes(<[u8; 4]>::try_from(b.as_slice()).ok()?))
        }
        // Windows keeps some numbers as text (Control Panel values).
        1 | 2 => {
            let t = raw_text(raw)?;
            let t = t.trim();
            t.parse::<u32>().ok().or_else(|| t.parse::<i32>().ok().map(|i| i as u32))
        }
        _ => None,
    }
}

fn value_matches(op: &SettingOp, raw: Option<&RegRawSnapshot>) -> bool {
    if let SettingOp::Flag { mask, set, default, .. } = op {
        let now = match raw {
            Some(r) => raw_dword(r),
            None => Some(*default),
        };
        return now.is_some_and(|v| (v & mask != 0) == *set);
    }
    let Some(raw) = raw else {
        return matches!(op, SettingOp::Absent { .. } | SettingOp::Item { present: false, .. })
            || op.flags().absent_ok;
    };
    match op {
        SettingOp::Dword { value, .. } => raw_dword(raw) == Some(*value),
        SettingOp::Text { value, expand, .. } => {
            raw.reg_type == if *expand { 2 } else { 1 } && raw_text(raw).as_deref() == Some(value)
        }
        SettingOp::Entry { entry, value, flags, .. } => match raw_text(raw) {
            Some(t) => match read_composite_entry(&t, entry, ";", "=") {
                Some(v) => v == *value,
                None => flags.absent_ok,
            },
            None => false,
        },
        SettingOp::Item { prefix, item, present, .. } => raw_text(raw).is_some_and(|t| {
            let entry = format!("{prefix}{item}");
            is_list_of(&t, &entry) && read_composite_entry(&t, &entry, ";", "").is_some() == *present
        }),
        SettingOp::Bit { byte, mask, bits, .. } => {
            raw.reg_type == 3
                && decode_hex(&raw.hex_bytes)
                    .is_ok_and(|b| b.get(*byte).is_some_and(|v| v & mask == bits & mask))
        }
        SettingOp::Time { days, .. } => {
            raw_time(raw).is_some_and(|t| (t > chrono::Utc::now()) == (*days > 0))
        }
        SettingOp::Absent { .. }
        | SettingOp::Service { .. }
        | SettingOp::Protection { .. }
        | SettingOp::Flag { .. }
        | SettingOp::Task { .. } => false,
    }
}

/// True when the operation's value does not exist (or is not a registry value).
fn value_absent(op: &SettingOp, backend: &dyn SystemBackend) -> bool {
    op.registry().is_some_and(|(hive, path, name)| {
        backend
            .reg_resolve_paths(hive, path, None, false)
            .is_ok_and(|ps| ps.iter().all(|p| backend.reg_get_raw(hive, p, name).is_none()))
    })
}

fn match_op(op: &SettingOp, backend: &dyn SystemBackend) -> OpMatch {
    match op {
        SettingOp::Service { service, start, .. } => match backend.get_service_start_type(service) {
            None => OpMatch::Missing,
            Some(s) if s == *start => OpMatch::Yes,
            Some(_) => OpMatch::No,
        },
        SettingOp::Protection { on, .. } => match backend.system_protection() {
            None => OpMatch::Missing,
            Some(now) if now == *on => OpMatch::Yes,
            Some(_) => OpMatch::No,
        },
        SettingOp::Task { task, enabled, .. } => match backend.get_task_enabled(task) {
            None => OpMatch::Missing,
            Some(e) if e == *enabled => OpMatch::Yes,
            Some(_) => OpMatch::No,
        },
        _ => {
            let Some((hive, path, name)) = op.registry() else {
                return OpMatch::Missing;
            };
            let paths = match backend.reg_resolve_paths(hive, path, None, false) {
                Ok(p) if !p.is_empty() => p,
                _ => return OpMatch::Missing,
            };
            for p in &paths {
                let raw = backend.reg_get_raw(hive, p, name);
                if raw.is_none() && backend.reg_read_denied(hive, p) {
                    return OpMatch::Denied(format!("{hive}\\{p}"));
                }
                if op.flags().only_if_key_exists && !backend.reg_key_exists(hive, p) {
                    return OpMatch::Missing;
                }
                if !value_matches(op, raw.as_ref()) {
                    return OpMatch::No;
                }
                if let SettingOp::Time { days, since: Some(start), .. } = op {
                    let from = backend.reg_get_raw(hive, p, start).as_ref().and_then(raw_time);
                    let to = raw.as_ref().and_then(raw_time);
                    let fits = from.zip(to).is_some_and(|(f, t)| {
                        ((t - f) - chrono::Duration::days(i64::from(*days))).num_hours().abs() <= 24
                    });
                    if !fits {
                        return OpMatch::No;
                    }
                }
            }
            OpMatch::Yes
        }
    }
}

fn not_applicable(def: &SettingDefinition, backend: &dyn SystemBackend) -> Option<SettingState> {
    let na = |r| Some(SettingState::NotApplicable(r));
    let req = &def.requires;
    if !req.builds.is_empty() || !req.editions.is_empty() {
        let os = match backend.detect_os() {
            Ok(os) => os,
            Err(e) => return Some(SettingState::Unreadable(e.to_string())),
        };
        let b = os.build_number;
        if !req.builds.is_empty()
            && !req.builds.iter().any(|r| b >= r.min && r.max.is_none_or(|m| b <= m))
        {
            return na(NotApplicable::Build);
        }
        if !is_edition_allowed(&req.editions, &os.edition) {
            return na(NotApplicable::Edition);
        }
    }
    if req.battery
        || req.lid
        || req.power_button
        || req.sleep_button
        || req.sleep
        || req.s3
        || req.hibernate
    {
        let Some(caps) = backend.power_capabilities() else {
            return Some(SettingState::Unreadable(
                "power capabilities could not be read".into(),
            ));
        };
        if req.battery && !caps.battery {
            return na(NotApplicable::NoBattery);
        }
        if req.lid && !caps.lid {
            return na(NotApplicable::NoLid);
        }
        if (req.power_button && !caps.power_button) || (req.sleep_button && !caps.sleep_button) {
            return na(NotApplicable::NoButton);
        }
        if (req.sleep && !caps.sleep) || (req.s3 && !caps.s3) {
            return na(NotApplicable::NoSleep);
        }
        if req.hibernate && !caps.hibernate {
            return na(NotApplicable::NoHibernation);
        }
    }
    if req.gpu.is_some() {
        let vendors: Vec<_> = backend.detect_gpus().into_iter().map(|g| g.vendor).collect();
        if !def.synthetic_tweak(Vec::new()).is_gpu_vendor_compatible(&vendors) {
            return na(NotApplicable::Gpu);
        }
    }
    None
}

fn read_choice(def: &SettingDefinition, backend: &dyn SystemBackend) -> SettingState {
    let mut matches = Vec::new();
    let mut any_present = false;
    for o in &def.options {
        let mut all = true;
        let mut checked = 0usize;
        for op in def.effective_ops(o).iter().filter(|op| !op.flags().write_only) {
            match match_op(op, backend) {
                OpMatch::Yes => checked += 1,
                OpMatch::No => {
                    checked += 1;
                    all = false;
                }
                OpMatch::Missing => {}
                OpMatch::Denied(what) => {
                    return SettingState::Unreadable(format!("access denied: {what}"));
                }
            }
        }
        any_present |= checked > 0;
        if all && checked > 0 {
            matches.push(o.id.as_str());
        }
    }
    match matches.as_slice() {
        _ if !any_present => SettingState::NotApplicable(NotApplicable::Missing),
        [one] => SettingState::Option((*one).to_string()),
        [] if def
            .options
            .iter()
            .flat_map(|o| &o.ops)
            .filter(|op| !op.flags().write_only)
            .all(|op| value_absent(op, backend)) =>
        {
            SettingState::NotSet
        }
        [] => SettingState::Custom,
        many => {
            tracing::error!("setting '{}' matches several options: {many:?}", def.id);
            SettingState::Custom
        }
    }
}

fn read_power(def: &SettingDefinition, backend: &dyn SystemBackend) -> SettingState {
    let Some(r) = &def.power else {
        return SettingState::NotApplicable(NotApplicable::Missing);
    };
    // A value can be left over in a plan although Windows no longer has the setting.
    let info = backend.power_setting_info(&r.subgroup, &r.setting);
    if info.choices.is_empty() && info.range.is_none() {
        return SettingState::NotApplicable(NotApplicable::Missing);
    }
    match backend.read_power_setting_exact(None, &r.subgroup, &r.setting) {
        Ok((ac, dc)) => SettingState::Power { ac, dc },
        Err(e) if is_unsupported_power_guid_error(&e) => {
            SettingState::NotApplicable(NotApplicable::Missing)
        }
        Err(e) => SettingState::Unreadable(e.to_string()),
    }
}

fn blocked(def: &SettingDefinition, backend: &dyn SystemBackend) -> Option<Blocked> {
    if def.touches_hkcu() && backend.hkcu_is_session_user() == Some(false) {
        return Some(Blocked::OtherUser);
    }
    if def.local_only && backend.is_remote_session() {
        return Some(Blocked::RemoteSession);
    }
    let by_policy = def.policies.iter().find_map(|p| {
        let (hive, path) = split_key(&p.key)?;
        let found = if p.name == "*" {
            backend.reg_key_exists(hive, path)
        } else {
            backend
                .reg_get_raw(hive, path, &p.name)
                .is_some_and(|raw| p.value.is_none_or(|v| raw_dword(&raw) == Some(v)))
        };
        found.then(|| Blocked::ManagedByPolicy(format!("{}\\{}", p.key, p.name)))
    });
    by_policy.or_else(|| {
        def.options.iter().flat_map(|o| &o.ops).find_map(|op| {
            let SettingOp::Item { key, name, prefix, item, .. } = op else { return None };
            let (hive, path, value) = op.registry()?;
            let text = raw_text(&backend.reg_get_raw(hive, path, value)?)?;
            (!is_list_of(&text, &format!("{prefix}{item}")))
                .then(|| Blocked::ManagedByPolicy(format!("{key}\\{name}")))
        })
    })
}

/// Read one setting.
pub fn scan_setting(def: &SettingDefinition, backend: &dyn SystemBackend) -> SettingScan {
    let state = not_applicable(def, backend).unwrap_or_else(|| match def.kind {
        Kind::Choice => read_choice(def, backend),
        Kind::Power => read_power(def, backend),
    });
    let blocked = if matches!(state, SettingState::NotApplicable(_)) {
        None
    } else {
        blocked(def, backend)
    };
    SettingScan { id: def.id.clone(), state, blocked }
}

/// Read every setting of a catalog.
pub fn scan_settings(defs: &[SettingDefinition], backend: &dyn SystemBackend) -> Vec<SettingScan> {
    defs.iter().map(|d| scan_setting(d, backend)).collect()
}
