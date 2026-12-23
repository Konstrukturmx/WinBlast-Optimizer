//! Applies and undoes Windows settings (`wintune`) through the tweak engine, so every change is
//! in the write-ahead ledger, is undone byte-exactly and holds the mutation lock.
//!
//! Every write is read back. A value Windows refuses or silently restores (for example under
//! Tamper Protection) is put back and reported as failed, never shown as applied.

use crate::backup::state_ledger::{LedgerEntry, StateLedger};
use crate::backend::SystemBackend;
use crate::core::error::{Result, SettingError};
use crate::core::risk::{PowerTargetScope, TweakAction, TweakDefinition};
use crate::core::wintune_catalog::{
    Kind, PowerRef, SettingDefinition, SettingOp, SettingValue, SettingValues,
};
use crate::executor::engine::{
    apply_tweak_with, mutation_guard, rollback_entries_since, undo_tweak_with, LedgerTarget,
    ABSENT_SENTINEL,
};
use crate::scanner::wintune_scanner::{
    absent_is_enough, flag_text, op_present, scan_setting, Blocked, SettingState,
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
                absent_is_default: false,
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
        SettingOp::Item { prefix, item, present, .. } => {
            let (hive, path, name) = reg(op)?;
            let value = if *present { "1" } else { ABSENT_SENTINEL }.to_string();
            TweakAction::CompositeStringKey {
                hive,
                path,
                name,
                entry_key: format!("{prefix}{item}"),
                optimized_entry_value: value.clone(),
                default_entry_value: value,
                pair_separator: ";".into(),
                // Bare items, no values.
                kv_separator: String::new(),
                trailing_separator: false,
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
        // Not a tweak action; see `apply_protection`.
        SettingOp::Protection { .. } => return None,
        // Needs the live value; see `action_for`.
        SettingOp::Flag { .. } => return None,
        SettingOp::Task { task, enabled, .. } => {
            TweakAction::ScheduledTask { task_path: task.clone(), enable: *enabled }
        }
    })
}

fn action_for(op: &SettingOp, backend: &dyn SystemBackend) -> Option<TweakAction> {
    if let SettingOp::Flag { .. } = op {
        let (hive, path, name) = op.registry()?;
        let text = flag_text(op, backend)?;
        return Some(text_action(hive.into(), path.into(), name.into(), text, false));
    }
    action_of(op)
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
        Blocked::CoolingMode => SettingError::OwnedByCooling,
        Blocked::RemoteSession => SettingError::RemoteSession,
    }
}

/// Owners of open undo entries on the same values, other than the setting itself.
pub fn other_owners(
    def: &SettingDefinition,
    scheme: &str,
    history: &[LedgerEntry],
) -> Vec<String> {
    let mut mine: Vec<LedgerTarget> =
        def.options.iter().flat_map(|o| &o.ops).filter_map(LedgerTarget::of_op).collect();
    if let Some(p) = &def.power {
        mine.extend(
            std::iter::once(&p.setting)
                .chain(&p.also)
                .map(|g| LedgerTarget::power(scheme, &p.subgroup, g)),
        );
    }
    let own = def.ledger_id();
    let mut out: Vec<String> = Vec::new();
    for e in history.iter().filter(|e| !e.rolled_back && e.tweak_id != own) {
        let hit = LedgerTarget::all(e).iter().any(|t| mine.iter().any(|m| m.overlaps(t)));
        if hit && !out.contains(&e.tweak_id) {
            out.push(e.tweak_id.clone());
        }
    }
    out
}

/// Keep related values in order (critical battery <= reserve <= low).
fn check_order(r: &PowerRef, ac: Option<u32>, dc: Option<u32>, backend: &dyn SystemBackend) -> Result<()> {
    let other = |id: &Option<String>| -> Option<(String, Option<u32>, Option<u32>)> {
        let id = id.as_ref()?;
        let o = crate::core::wintune_catalog::find(id)?.power.as_ref()?;
        let (a, d) = backend.read_power_setting_exact(None, &o.subgroup, &o.setting).ok()?;
        Some((id.clone(), a, d))
    };
    if let Some((id, a, d)) = other(&r.at_least) {
        for (new, limit) in [(ac, a), (dc, d)] {
            if let (Some(n), Some(l)) = (new, limit) {
                if n < l {
                    return Err(SettingError::BelowOther { other: id, limit: l }.into());
                }
            }
        }
    }
    if let Some((id, a, d)) = other(&r.at_most) {
        for (new, limit) in [(ac, a), (dc, d)] {
            if let (Some(n), Some(l)) = (new, limit) {
                if n > l {
                    return Err(SettingError::AboveOther { other: id, limit: l }.into());
                }
            }
        }
    }
    Ok(())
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
    check_order(r, ac, dc, backend)?;
    let (a, d) = (ac.unwrap_or_default(), dc.unwrap_or_default());
    let scheme = backend.get_active_power_scheme()?;
    // P-core variants go along, but only where their current value can be recorded for undo.
    let also = r.also.iter().filter(|g| {
        backend.read_power_setting_exact(Some(&scheme), &r.subgroup, g).is_ok_and(|(la, ld)| {
            (ac.is_none() || la.is_some()) && (dc.is_none() || ld.is_some())
        })
    });
    Ok(std::iter::once(&r.setting)
        .chain(also)
        .map(|g| TweakAction::PowerCfgSetting {
            subgroup_guid: r.subgroup.clone(),
            setting_guid: g.clone(),
            scheme_guid: Some(scheme.clone()),
            optimized_ac: a,
            optimized_dc: d,
            default_ac: a,
            default_dc: d,
            scope,
            unhide_attribute: false,
        })
        .collect())
}

/// True when every P-core variant that exists holds the value too.
fn also_kept(
    def: &SettingDefinition,
    ac: Option<u32>,
    dc: Option<u32>,
    backend: &dyn SystemBackend,
) -> bool {
    let Some(r) = &def.power else { return true };
    r.also.iter().all(|g| match backend.read_power_setting_exact(None, &r.subgroup, g) {
        Ok((a, d)) => {
            (ac.is_none() || a.is_none() || a == ac) && (dc.is_none() || d.is_none() || d == dc)
        }
        Err(_) => true, // not on this CPU
    })
}

/// Turn System Protection on or off, with the undo row written first.
fn apply_protection(
    def: &SettingDefinition,
    on: bool,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<usize> {
    let name = |on: bool| if on { "on" } else { "off" };
    let before = backend.system_protection().ok_or(SettingError::NotAvailable)?;
    if before == on {
        return Ok(0);
    }
    let since = ledger.last_id()?;
    let id = ledger.begin_change(&def.ledger_id(), "SystemProtection:C:", name(before), name(on))?;
    let done = backend.set_system_protection(on);
    ledger.commit_change(id)?;
    let kept = done.and_then(|()| match backend.system_protection() {
        Some(now) if now == on => Ok(1),
        _ => Err(SettingError::NotKept.into()),
    });
    if kept.is_err() {
        let failed = rollback_entries_since(&def.ledger_id(), since, ledger, backend);
        if failed > 0 {
            return Err(SettingError::NotKeptNotUndone(failed).into());
        }
    }
    kept
}

/// Set a setting. Returns how many values changed (0 = it already was that way).
pub fn apply_setting(
    def: &SettingDefinition,
    value: &SettingValue,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<usize> {
    if def.read_only {
        return Err(SettingError::ReadOnly.into());
    }
    let _lock = mutation_guard();
    let scan = scan_setting(def, backend);
    if let Some(b) = &scan.blocked {
        return Err(blocked_error(b).into());
    }
    if def.power.is_some() {
        let scheme = backend.get_active_power_scheme()?;
        let owners = other_owners(def, &scheme, &ledger.get_history()?);
        if owners.iter().any(|o| o == crate::modes::thermal_modes::LEDGER_ID) {
            return Err(SettingError::OwnedByCooling.into());
        }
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

    if let SettingValue::Option(id) = value {
        if let Some(SettingOp::Protection { on, .. }) = def.option(id).and_then(|o| o.ops.first()) {
            return apply_protection(def, *on, ledger, backend);
        }
    }

    let actions: Vec<TweakAction> = match (value, &scan.state) {
        // Already chosen: rewriting it (a pause would start again) is not what was asked for.
        (SettingValue::Option(id), SettingState::Option(now)) if id == now => return Ok(0),
        (SettingValue::Option(id), _) if def.kind == Kind::Choice => {
            let option = def.option(id).ok_or(SettingError::WrongValue)?;
            def.effective_ops(option)
                .iter()
                .filter(|op| op_present(op, backend) && !absent_is_enough(op, backend))
                .filter_map(|op| action_for(op, backend))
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
            (ac.is_none() || ac == now_ac)
                && (dc.is_none() || dc == now_dc)
                && also_kept(def, *ac, *dc, backend)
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
    let mut open: Vec<_> =
        known.iter().filter_map(|(id, v)| Some((id, catalog.iter().find(|d| &d.id == id)?, v))).collect();
    // Values that have to stay in order (battery levels) may only fit after a later one was set.
    loop {
        let before = open.len();
        report.failed.clear();
        open.retain(|(id, def, v)| match apply_setting(def, v, ledger, backend) {
            Ok(_) => {
                report.applied.push((*id).clone());
                false
            }
            Err(e) => {
                report.failed.push(((*id).clone(), e));
                true
            }
        });
        let order = |e: &crate::core::error::WinBlastError| {
            matches!(
                e,
                crate::core::error::WinBlastError::Setting(
                    SettingError::BelowOther { .. } | SettingError::AboveOther { .. }
                )
            )
        };
        if open.len() == before || !report.failed.iter().any(|(_, e)| order(e)) {
            break;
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
                        && !matches!(op, SettingOp::Time { .. } | SettingOp::Item { .. })
                })
                .filter_map(action_of)
                .collect();
            (!actions.is_empty()).then(|| d.synthetic_tweak(actions))
        })
        .collect()
}
