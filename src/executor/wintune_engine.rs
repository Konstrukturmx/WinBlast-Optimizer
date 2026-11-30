//! Applies and undoes Windows settings (`wintune`) through the tweak engine, so every change is
//! in the write-ahead ledger, is undone byte-exactly and holds the mutation lock.
//!
//! Every write is read back. A value Windows refuses or silently restores (for example under
//! Tamper Protection) is put back and reported as failed, never shown as applied.

use crate::backup::state_ledger::StateLedger;
use crate::core::backend::SystemBackend;
use crate::core::error::{Result, SettingError};
use crate::core::risk::{PowerTargetScope, TweakAction, TweakDefinition};
use crate::core::wintune_catalog::{
    Kind, SettingDefinition, SettingOp, SettingValue, SettingValues,
};
use crate::executor::engine::{
    apply_tweak_with, mutation_guard, rollback_entries_since, undo_tweak_with, ABSENT_SENTINEL,
};
use crate::scanner::wintune_scanner::{
    absent_is_enough, op_present, scan_setting, Blocked, SettingState,
};

fn action_of(op: &SettingOp) -> Option<TweakAction> {
    let reg = |op: &SettingOp| {
        op.registry().map(|(h, p, n)| (h.to_string(), p.to_string(), n.to_string()))
    };
    Some(match op {
        SettingOp::Dword { value, .. } => {
            let (hive, path, name) = reg(op)?;
            TweakAction::RegistryDword {
                hive,
                path,
                name,
                optimized_value: *value,
                default_value: *value,
                only_if_key_exists: op.flags().only_if_key_exists,
            }
        }
        SettingOp::Text { value, expand, .. } => {
            let (hive, path, name) = reg(op)?;
            text_action(hive, path, name, value.clone(), *expand)
        }
        SettingOp::Time { days, .. } => {
            let (hive, path, name) = reg(op)?;
            let at = chrono::Utc::now() + chrono::Duration::days(i64::from(*days));
            text_action(hive, path, name, at.format("%Y-%m-%dT%H:%M:%SZ").to_string(), false)
        }
        SettingOp::Absent { .. } => {
            let (hive, path, name) = reg(op)?;
            text_action(hive, path, name, ABSENT_SENTINEL.to_string(), false)
        }
        SettingOp::Entry { entry, value, .. } => {
            let (hive, path, name) = reg(op)?;
            TweakAction::CompositeStringKey {
                hive,
                path,
                name,
                entry_key: entry.clone(),
                optimized_entry_value: value.clone(),
                default_entry_value: value.clone(),
                pair_separator: ";".into(),
                kv_separator: "=".into(),
                trailing_separator: true,
            }
        }
        SettingOp::Bit { byte, min_length, mask, bits, template, .. } => {
            let (hive, path, name) = reg(op)?;
            TweakAction::RegistryBinaryBit {
                hive,
                path,
                name,
                byte_index: *byte,
                min_length: *min_length,
                bit_mask: *mask,
                optimized_bits: *bits,
                default_bits: *bits,
                create_if_missing: template.is_some(),
                default_full_hex: template.clone(),
            }
        }
        SettingOp::Service { service, start, .. } => TweakAction::ServiceState {
            service_name: service.clone(),
            target_start_type: *start,
            default_start_type: *start,
        },
        SettingOp::Task { task, enabled, .. } => {
            TweakAction::ScheduledTask { task_path: task.clone(), enable: *enabled }
        }
    })
}

fn text_action(
    hive: String,
    path: String,
    name: String,
    value: String,
    expand_sz: bool,
) -> TweakAction {
    TweakAction::RegistryString {
        hive,
        path,
        name,
        optimized_value: value.clone(),
        default_value: value,
        expand_sz,
        absent_is_default: false,
        case_insensitive: false,
    }
}

/// Editing part of a value (one entry, one bit) needs the value to have the expected type; with
/// any other type the original could not be restored exactly.
fn refuse_foreign_types(actions: &[TweakAction], backend: &dyn SystemBackend) -> Result<()> {
    for a in actions {
        let (hive, path, name, types): (_, _, _, &[u32]) = match a {
            TweakAction::CompositeStringKey { hive, path, name, .. } => (hive, path, name, &[1]),
            TweakAction::RegistryBinaryBit { hive, path, name, .. } => (hive, path, name, &[3]),
            _ => continue,
        };
        if let Some(raw) = backend.reg_get_raw(hive, path, name) {
            if !types.contains(&raw.reg_type) {
                return Err(SettingError::ForeignType(format!("{hive}\\{path}\\{name}")).into());
            }
        }
    }
    Ok(())
}

fn blocked_error(b: &Blocked) -> SettingError {
    match b {
        Blocked::ManagedByPolicy(p) => SettingError::ManagedByPolicy(p.clone()),
        Blocked::OtherUser => SettingError::OtherUser,
    }
}

fn power_actions(
    def: &SettingDefinition,
    ac: Option<u32>,
    dc: Option<u32>,
    live: (Option<u32>, Option<u32>),
    backend: &dyn SystemBackend,
) -> Result<Vec<TweakAction>> {
    let r = def.power.as_ref().ok_or(SettingError::NotAvailable)?;
    let scope = match (ac, dc) {
        (Some(_), Some(_)) => PowerTargetScope::AcAndDc,
        (Some(_), None) => PowerTargetScope::AcOnly,
        (None, Some(_)) => PowerTargetScope::DcOnly,
        (None, None) => return Err(SettingError::WrongValue.into()),
    };
    // Without a real prior value the change could not be undone.
    if (ac.is_some() && live.0.is_none()) || (dc.is_some() && live.1.is_none()) {
        return Err(SettingError::Unreadable(r.setting.clone()).into());
    }
    let info = backend.power_setting_info(&r.subgroup, &r.setting);
    for v in [ac, dc].into_iter().flatten() {
        info.check(v)?;
    }
    let (a, d) = (ac.unwrap_or_default(), dc.unwrap_or_default());
    Ok(vec![TweakAction::PowerCfgSetting {
        subgroup_guid: r.subgroup.clone(),
        setting_guid: r.setting.clone(),
        scheme_guid: Some(backend.get_active_power_scheme()?),
        optimized_ac: a,
        optimized_dc: d,
        default_ac: a,
        default_dc: d,
        scope,
        unhide_attribute: false,
    }])
}

/// Set a setting. Returns how many values changed (0 = it already was that way).
pub fn apply_setting(
    def: &SettingDefinition,
    value: &SettingValue,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<usize> {
    let _lock = mutation_guard();
    let scan = scan_setting(def, backend);
    if let Some(b) = &scan.blocked {
        return Err(blocked_error(b).into());
    }
    match &scan.state {
        SettingState::NotApplicable(_) => {
            return Err(SettingError::NotAvailable.into());
        }
        SettingState::Unreadable(e) => {
            return Err(SettingError::Unreadable(e.clone()).into());
        }
        _ => {}
    }

    let actions: Vec<TweakAction> = match (value, &scan.state) {
        // Already chosen: rewriting it (a pause would start again) is not what was asked for.
        (SettingValue::Option(id), SettingState::Option(now)) if id == now => return Ok(0),
        (SettingValue::Option(id), _) if def.kind == Kind::Choice => {
            let option = def.option(id).ok_or(SettingError::WrongValue)?;
            def.effective_ops(option)
                .iter()
                .filter(|op| op_present(op, backend) && !absent_is_enough(op, backend))
                .filter_map(action_of)
                .collect()
        }
        (SettingValue::Power { ac, dc }, SettingState::Power { ac: live_ac, dc: live_dc }) => {
            power_actions(def, *ac, *dc, (*live_ac, *live_dc), backend)?
        }
        _ => {
            return Err(SettingError::WrongValue.into());
        }
    };

    refuse_foreign_types(&actions, backend)?;
    let before = ledger.last_id()?;
    let tweak = def.synthetic_tweak(actions);
    let changed = apply_tweak_with(&tweak, ledger, backend)?;

    let after = scan_setting(def, backend).state;
    let ok = match (value, &after) {
        (SettingValue::Option(id), SettingState::Option(now)) => id == now,
        (SettingValue::Power { ac, dc }, SettingState::Power { ac: now_ac, dc: now_dc }) => {
            (ac.is_none() || ac == now_ac) && (dc.is_none() || dc == now_dc)
        }
        _ => false,
    };
    if !ok {
        let failed = rollback_entries_since(&tweak.id, before, ledger, backend);
        return Err(match failed {
            0 => SettingError::NotKept,
            n => SettingError::NotKeptNotUndone(n),
        }
        .into());
    }
    Ok(changed)
}

/// Put a setting back to what it was before WinBlast first changed it. `None` = never changed.
pub fn undo_setting(
    def: &SettingDefinition,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<Option<usize>> {
    let _lock = mutation_guard();
    if def.touches_hkcu() && backend.hkcu_is_session_user() == Some(false) {
        return Err(blocked_error(&Blocked::OtherUser).into());
    }
    undo_tweak_with(&def.ledger_id(), ledger, backend)
}

/// Outcome of applying imported values.
#[derive(Debug, Default)]
pub struct ImportReport {
    pub applied: Vec<String>,
    /// `(setting id, reason)`.
    pub failed: Vec<(String, crate::core::error::WinBlastError)>,
    /// Ids or options this version does not know; kept for the user to see.
    pub unknown: Vec<String>,
}

/// Apply imported values one by one; one failure does not stop the rest.
pub fn apply_imported(
    catalog: &[SettingDefinition],
    values: &SettingValues,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> ImportReport {
    let (known, unknown) = crate::core::wintune_catalog::split_known(catalog, values);
    let mut report =
        ImportReport { unknown: unknown.into_keys().collect(), ..ImportReport::default() };
    for (id, v) in &known {
        let Some(def) = catalog.iter().find(|d| &d.id == id) else { continue };
        match apply_setting(def, v, ledger, backend) {
            Ok(_) => report.applied.push(id.clone()),
            Err(e) => report.failed.push((id.clone(), e)),
        }
    }
    report
}

/// Definitions for the Windows Setup file. Only `unattend_safe` choices are included, and
/// operations that depend on this PC (conditional keys, services, tasks) are left out.
pub fn unattend_tweaks(
    catalog: &[SettingDefinition],
    values: &SettingValues,
) -> Vec<TweakDefinition> {
    catalog
        .iter()
        .filter(|d| d.unattend_safe)
        .filter_map(|d| {
            let Some(SettingValue::Option(id)) = values.get(&d.id) else { return None };
            let actions: Vec<TweakAction> = d
                .effective_ops(d.option(id)?)
                .iter()
                .filter(|op| {
                    op.registry().is_some_and(|(_, path, _)| !path.contains('<'))
                        && !op.flags().only_if_key_exists
                        && !matches!(op, SettingOp::Time { .. })
                })
                .filter_map(action_of)
                .collect();
            (!actions.is_empty()).then(|| d.synthetic_tweak(actions))
        })
        .collect()
}
