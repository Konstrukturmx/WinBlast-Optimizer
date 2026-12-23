//! Core execution engine — applies tweaks atomically with ledger tracking,
//! handles missing pre-mutation sentinel rollback (`__ABSENT__`), and supports `SystemBackend`.

use crate::backup::state_ledger::{LedgerEntry, StateLedger};
use crate::backend::{is_unsupported_power_guid_error, RealBackend, SystemBackend};
use crate::core::error::{Result, WinBlastError};
use crate::core::reg_helpers::{
    decode_hex, escape_pipe, format_pipe_reg_target, merge_composite_pair, parse_pipe_reg_target,
    unescape_pipe, RegRawSnapshot, RegTreeSnapshot,
};
use crate::core::risk::{OptionalFeatureKind, PowerTargetScope, TweakAction, TweakDefinition};

/// Sentinel persisted in `StateLedger` when a registry value, absent service, or absent task
/// did not exist before mutation so rollback cleans up accurately instead of inventing keys/crashing.
pub const ABSENT_SENTINEL: &str = "__ABSENT__";
const VAL_ABSENT_SENTINEL: &str = "__VAL_ABSENT__";
const SUBKEY_ABSENT_SENTINEL: &str = "__KEY_ABSENT__";


/// Serialises every system mutation — Instant-mode toggles, batch apply/undo, Auto-Tune and
/// ledger rollback — so two workers never interleave on the same value (F-14). Re-entrant per
/// thread, because batch functions call the single-tweak functions.
static MUTATION_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

thread_local! {
    static HOLDS_MUTATION_LOCK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Held for the duration of one mutation entry point; see [`mutation_guard`].
pub struct MutationGuard {
    guard: Option<std::sync::MutexGuard<'static, ()>>,
}

impl Drop for MutationGuard {
    fn drop(&mut self) {
        if self.guard.take().is_some() {
            HOLDS_MUTATION_LOCK.with(|h| h.set(false));
        }
    }
}

/// Take the global mutation lock (a no-op if this thread already holds it).
pub fn mutation_guard() -> MutationGuard {
    if HOLDS_MUTATION_LOCK.with(|h| h.get()) {
        return MutationGuard { guard: None };
    }
    let guard = MUTATION_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    HOLDS_MUTATION_LOCK.with(|h| h.set(true));
    MutationGuard { guard: Some(guard) }
}

/// Write-ahead wrapper for changes made outside the tweak engine (A1, A6): takes the mutation
/// lock, records the change **before** making it and confirms it afterwards. If the change fails
/// the row is still kept (committed): the closure may have changed part of the system (some USB
/// hubs, some hosts lines) before the error, and restoring an unchanged prior is harmless — the
/// same rule as [`StateLedger::reconcile_pending`]. Irreversible kinds (clean-up, AppX) are
/// dropped on failure instead, because undo cannot restore them anyway and the history must not
/// show a change that may not have happened. Without a ledger the change is refused, because it
/// could not be undone (A7).
pub fn record_then_change<T, E: std::fmt::Display>(
    ledger: Option<&StateLedger>,
    tweak_id: &str,
    action_type: &str,
    original: &str,
    new_value: &str,
    change: impl FnOnce() -> std::result::Result<T, E>,
) -> std::result::Result<T, String> {
    let _lock = mutation_guard();
    let Some(l) = ledger else {
        return Err(
            "Undo history is unavailable (the change ledger could not be opened), so this change was not made."
                .to_string(),
        );
    };
    let id = l
        .begin_change(tweak_id, action_type, original, new_value)
        .map_err(|e| format!("Could not record the change before making it: {e}"))?;
    match change() {
        Ok(v) => {
            if let Err(e) = l.commit_change(id) {
                tracing::warn!("ledger commit of entry {id} failed: {e}");
            }
            Ok(v)
        }
        Err(e) => {
            if crate::backup::state_ledger::is_reversible_action(action_type) {
                if let Err(ce) = l.commit_change(id) {
                    tracing::warn!("ledger commit of failed entry {id} failed: {ce}");
                }
            } else if let Err(de) = l.discard_change(id) {
                tracing::warn!("ledger discard of entry {id} failed: {de}");
            }
            Err(e.to_string())
        }
    }
}

/// Undo a tweak by rolling back every reversible change WinBlast recorded for it, newest first,
/// so the user's own prior values come back (A4) — not catalog defaults. Returns `None` when
/// nothing is recorded for the tweak; the caller then decides whether to reset to defaults.
pub fn undo_tweak_with(
    tweak_id: &str,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<Option<usize>> {
    let _lock = mutation_guard();
    let mut entries: Vec<LedgerEntry> = Vec::new();
    ledger.for_each_history_by_tweak(tweak_id, |view| {
        if !view.rolled_back && view.is_reversible() {
            entries.push(view.to_owned());
        }
        true
    })?;
    if entries.is_empty() {
        return Ok(None);
    }
    undo_entries(entries, ledger, backend).map(Some)
}

/// [`undo_tweak_with`] for the cooling modes: their own levers do not count as a newer change,
/// because the mode writes them again right after.
pub fn undo_tweak_under_cooling_mode(
    tweak_id: &str,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<Option<usize>> {
    let _lock = mutation_guard();
    let history = ledger.get_history()?;
    let mut entries: Vec<&LedgerEntry> = history
        .iter()
        .filter(|e| e.tweak_id == tweak_id && !e.rolled_back && e.is_reversible())
        .collect();
    if entries.is_empty() {
        return Ok(None);
    }
    entries.sort_by_key(|e| std::cmp::Reverse(e.id));
    let ignored: std::collections::HashSet<i64> = history
        .iter()
        .filter(|e| e.tweak_id == crate::modes::thermal_modes::LEDGER_ID)
        .map(|e| e.id)
        .collect();
    for e in &entries {
        refuse_if_changed_later(e, &history, &ignored)?;
    }
    roll_back_all(entries.into_iter(), ledger, backend).map(Some)
}

/// Roll back every entry; one that cannot be restored does not keep the others from it. The
/// failed ones stay recorded and are named in the error.
fn roll_back_all<'a>(
    entries: impl Iterator<Item = &'a LedgerEntry>,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<usize> {
    let (mut done, mut first, mut failed) = (0usize, None, 0usize);
    for e in entries {
        match rollback_entry_unchecked(e, ledger, backend) {
            Ok(()) => done += 1,
            Err(err) => {
                tracing::warn!("undo of entry {} ({}) failed: {err}", e.id, e.action_type);
                failed += 1;
                first.get_or_insert(err);
            }
        }
    }
    match first {
        None => Ok(done),
        // A single failure keeps its own error (callers and messages know its kind).
        Some(err) if failed == 1 && done == 0 => Err(err),
        Some(err) => Err(WinBlastError::Rollback(format!("{failed} of {} changes: {err}", failed + done))),
    }
}

/// Roll back a set of entries newest first. All of them are checked before any is undone, so a
/// refused undo changes nothing.
fn undo_entries(
    mut entries: Vec<LedgerEntry>,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<usize> {
    entries.sort_by_key(|e| std::cmp::Reverse(e.id));
    let history = ledger.get_history()?;
    let going: std::collections::HashSet<i64> = entries.iter().map(|e| e.id).collect();
    for e in &entries {
        refuse_if_changed_later(e, &history, &going)?;
    }
    roll_back_all(entries.iter(), ledger, backend)
}

/// What a ledger row changed. Two rows conflict when their targets overlap.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LedgerTarget {
    base: String,
    /// Entry of a composite text value.
    entry: Option<String>,
    /// `(byte, mask)` of a binary value; mask 0xff when unknown.
    bits: Option<(usize, u8)>,
    /// A whole key tree.
    tree: bool,
}

impl LedgerTarget {
    pub(crate) fn power(scheme: &str, subgroup: &str, setting: &str) -> Self {
        let n = crate::hardware::power::normalize_guid_str;
        Self::whole(format!("power|{}|{}|{}", n(scheme), n(subgroup), n(setting)))
    }

    /// Target of one settings-catalog operation.
    pub(crate) fn of_op(op: &crate::core::wintune_catalog::SettingOp) -> Option<Self> {
        use crate::core::wintune_catalog::SettingOp;
        let mut t = match op {
            SettingOp::Service { service, .. } => return Some(Self::whole(format!("svc|{}", service.trim()))),
            SettingOp::Task { task, .. } => return Some(Self::whole(format!("task|{}", task.trim()))),
            SettingOp::Protection { .. } => return Some(Self::whole("SystemProtection|C:".into())),
            _ => {
                let (h, p, n) = op.registry()?;
                let name = crate::core::risk::normalize_reg_value_name(n);
                Self::whole(format!("reg|{h}\\{}|{name}", p.trim_matches('\\')))
            }
        };
        match op {
            SettingOp::Entry { entry, .. } => t.entry = Some(entry.to_lowercase()),
            SettingOp::Item { prefix, item, .. } => {
                t.entry = Some(format!("{prefix}{item}").to_lowercase());
            }
            SettingOp::Bit { byte, mask, .. } => t.bits = Some((*byte, *mask)),
            _ => {}
        }
        Some(t)
    }

    /// Everything a row changed.
    pub(crate) fn all(e: &LedgerEntry) -> Vec<Self> {
        use crate::{hardware::parking, modes::thermal_modes::LeverValue};
        let raw = e.action_type.strip_prefix("Revert:").unwrap_or(&e.action_type);
        match raw.split(':').next() {
            Some("ThermalLever") => match LeverValue::from_json(&e.original_value) {
                Some(LeverValue::Power { scheme, setting, .. }) => {
                    vec![Self::power(&scheme, parking::SUB_PROCESSOR, &setting)]
                }
                _ => Vec::new(),
            },
            Some("CoreParking") => parking::ParkingSnapshot::deserialize(&e.original_value)
                .and_then(|s| s.scheme)
                .map(|scheme| {
                    [parking::CPMINCORES, parking::CPMAXCORES, parking::CPMINCORES1, parking::CPMAXCORES1]
                        .into_iter()
                        .map(|g| Self::power(&scheme, parking::SUB_PROCESSOR, g))
                        .collect()
                })
                .unwrap_or_default(),
            _ => {
                let priors = exact_priors(&e.original_value).into_iter().map(|p| match p {
                    ExactPrior::Reg(h, p, n, _) => Self::whole(format!(
                        "reg|{}\\{}|{}",
                        h.trim(),
                        p.trim().trim_matches('\\'),
                        crate::core::risk::normalize_reg_value_name(&n)
                    )),
                    ExactPrior::Power(scheme, sub, set, ..) => Self::power(&scheme, &sub, &set),
                });
                Self::parse(e).into_iter().chain(priors).collect()
            }
        }
    }

    fn whole(base: String) -> Self {
        Self { base: base.to_lowercase(), entry: None, bits: None, tree: false }
    }

    fn parse(e: &LedgerEntry) -> Option<Self> {
        let raw = e.action_type.strip_prefix("Revert:").unwrap_or(&e.action_type);
        let (kind, target) = raw.split_once(':')?;
        let reg = |t: &str| {
            let t = t.rsplit_once("|vendor=").map_or(t, |(l, _)| l);
            parse_pipe_reg_target(t).ok().map(|(h, p, n)| {
                Self::whole(format!(
                    "reg|{}\\{}|{}",
                    h.trim(),
                    p.trim().trim_matches('\\'),
                    crate::core::risk::normalize_reg_value_name(&n)
                ))
            })
        };
        match kind {
            "RegistryValue" | "RegistryString" | "RegistryDelete" | "RegistryDynamicDword" => {
                reg(target)
            }
            "RegistryDword" if target.contains('|') => reg(target),
            "RegistryDword" => {
                let (hp, n) = target.rsplit_once('\\')?;
                Some(Self::whole(format!("reg|{hp}|{n}")))
            }
            "RegistryBinaryBit" => {
                let mut segs = target.splitn(3, '|');
                let (a, b) = (segs.next()?, segs.next()?);
                let byte = segs.next().and_then(|s| s.parse::<usize>().ok());
                let mask = e.new_value.split_once('|').and_then(|(m, _)| m.parse::<u8>().ok());
                let mut t = reg(&format!("{a}|{b}"))?;
                t.bits = byte.map(|b| (b, mask.unwrap_or(0xff)));
                Some(t)
            }
            "CompositeStringKey" => {
                let mut segs = target.split('|');
                let left = format!("{}|{}", segs.next()?, segs.next()?);
                let (base, entry) = left.split_once('#')?;
                let mut t = reg(base)?;
                t.entry = Some(unescape_pipe(entry).to_lowercase());
                Some(t)
            }
            "RegistryDeleteTree" => {
                let (h, p) = target.split_once('\\')?;
                let mut t =
                    Self::whole(format!("reg|{}\\{}", h.trim(), unescape_pipe(p).trim_matches('\\')));
                t.tree = true;
                Some(t)
            }
            "PowerCfgSetting" => Some(Self::whole(format!("power|{target}"))),
            "ServiceState" => Some(Self::whole(format!("svc|{}", target.trim()))),
            "ScheduledTask" => Some(Self::whole(format!("task|{}", target.trim()))),
            "DnsConfig" | "SystemProtection" => Some(Self::whole(format!("{kind}|{}", target.trim()))),
            _ => None,
        }
    }

    pub(crate) fn overlaps(&self, o: &Self) -> bool {
        let inside = |tree: &Self, v: &Self| {
            v.base
                .strip_prefix(&tree.base)
                .is_some_and(|r| r.is_empty() || r.starts_with('\\') || r.starts_with('|'))
        };
        if self.tree || o.tree {
            return (self.tree && inside(self, o)) || (o.tree && inside(o, self));
        }
        if self.base != o.base {
            return false;
        }
        if let (Some(a), Some(b)) = (&self.entry, &o.entry) {
            return a == b;
        }
        if let (Some((b1, m1)), Some((b2, m2))) = (self.bits, o.bits) {
            return b1 == b2 && m1 & m2 != 0;
        }
        true
    }
}

/// Undoing a row restores the value from before it. If something else changed the same value
/// later and is still active, that would silently destroy the newer change, so it is refused.
fn refuse_if_changed_later(
    entry: &LedgerEntry,
    history: &[LedgerEntry],
    also_undone: &std::collections::HashSet<i64>,
) -> Result<()> {
    let targets = LedgerTarget::all(entry);
    if targets.is_empty() {
        return Ok(());
    }
    let newer = history.iter().find(|h| {
        h.id > entry.id
            && !h.rolled_back
            && !also_undone.contains(&h.id)
            && LedgerTarget::all(h).iter().any(|t| targets.iter().any(|x| t.overlaps(x)))
    });
    match newer {
        Some(n) => Err(crate::core::error::SettingError::ChangedLater {
            owner: n.tweak_id.clone(),
            entry: n.id,
        }
        .into()),
        None => Ok(()),
    }
}

/// Undo what `owner` recorded after entry `since`, newest first. Returns how many rows failed.
pub(crate) fn rollback_entries_since(
    owner: &str,
    since: i64,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> usize {
    let Ok(history) = ledger.get_history() else {
        return 1;
    };
    let mut rows: Vec<&LedgerEntry> =
        history.iter().filter(|e| e.id > since && e.tweak_id == owner && !e.rolled_back).collect();
    rows.sort_by_key(|e| std::cmp::Reverse(e.id));
    rows.into_iter()
        .filter(|e| match rollback_entry_unchecked(e, ledger, backend) {
            Ok(()) => false,
            Err(err) => {
                tracing::warn!("undo of entry {} failed: {err}", e.id);
                true
            }
        })
        .count()
}

/// Turn tweaks off: undo what WinBlast recorded, or — when nothing is recorded (the setting was
/// already optimized before WinBlast) — reset it to the Windows default.
/// "Off" (2.0: one meaning): put back the values recorded before WinBlast changed them, for
/// several tweaks at once. Never falls back to the Windows default: the ids that have no recorded
/// earlier value are returned unchanged, so the window can say so and offer "Windows default".
pub fn undo_tweaks_by_id_with(
    ids: &[String],
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<(usize, Vec<String>)> {
    let _lock = mutation_guard();
    // All recorded rows together in one newest-first order: tweaks of the same batch that
    // changed the same value must not block each other.
    let rows: Vec<LedgerEntry> = ledger
        .get_history()?
        .into_iter()
        .filter(|e| !e.rolled_back && e.is_reversible() && ids.contains(&e.tweak_id))
        .collect();
    let recorded: std::collections::HashSet<String> = rows.iter().map(|e| e.tweak_id.clone()).collect();
    let count = undo_entries(rows, ledger, backend)?;
    let unrecorded = ids.iter().filter(|id| !recorded.contains(*id)).cloned().collect();
    Ok((count, unrecorded))
}

/// What [`undo_tweaks_of_batches_with`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BatchUndo {
    /// Tweaks whose rows of their batch were undone.
    pub undone: Vec<String>,
    /// Tweaks whose rows of their batch were already undone (or never written): nothing to do.
    pub gone: Vec<String>,
    /// Tweaks that could not be undone, with the reason (they stay as they are).
    pub failed: Vec<(String, String)>,
}

/// Undo only the rows that one batch recorded for one tweak, for each `(tweak id, batch id)` pair
/// (named profiles: a switch takes back what an earlier switch applied, never a change the user
/// made otherwise, even to the same tweak). Like [`undo_tweaks_by_id_with`] the rows are undone
/// together, newest first; a value changed again later is refused. When the rows can't all be
/// undone together, each tweak is tried alone so one refusal does not keep the others.
pub fn undo_tweaks_of_batches_with(
    pairs: &[(String, String)],
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<BatchUndo> {
    let _lock = mutation_guard();
    let mut out = BatchUndo::default();
    if pairs.is_empty() {
        return Ok(out);
    }
    let mut rows_of: std::collections::HashMap<i64, &str> = std::collections::HashMap::new();
    for (_, batch) in pairs {
        for id in ledger.batch_entries(batch)? {
            rows_of.insert(id, batch.as_str());
        }
    }
    let wanted: std::collections::HashSet<(&str, &str)> = pairs.iter().map(|(t, b)| (t.as_str(), b.as_str())).collect();
    let rows: Vec<LedgerEntry> = ledger
        .get_history()?
        .into_iter()
        .filter(|e| {
            !e.rolled_back
                && e.is_reversible()
                && rows_of.get(&e.id).is_some_and(|b| wanted.contains(&(e.tweak_id.as_str(), *b)))
        })
        .collect();
    let mut tweaks: Vec<String> = Vec::new();
    for (t, _) in pairs {
        if !tweaks.contains(t) {
            tweaks.push(t.clone());
        }
    }
    let has_rows = |t: &str| rows.iter().any(|e| e.tweak_id == t);
    out.gone = tweaks.iter().filter(|t| !has_rows(t)).cloned().collect();
    let with_rows: Vec<String> = tweaks.into_iter().filter(|t| has_rows(t)).collect();
    if with_rows.is_empty() {
        return Ok(out);
    }
    if undo_entries(rows.clone(), ledger, backend).is_ok() {
        out.undone = with_rows;
        return Ok(out);
    }
    // Together failed: part may be undone already; the history says what is left.
    let left: std::collections::HashSet<i64> =
        ledger.get_history()?.into_iter().filter(|e| !e.rolled_back).map(|e| e.id).collect();
    for t in with_rows {
        let mine: Vec<LedgerEntry> = rows.iter().filter(|e| e.tweak_id == t && left.contains(&e.id)).cloned().collect();
        if mine.is_empty() {
            out.undone.push(t);
            continue;
        }
        match undo_entries(mine, ledger, backend) {
            Ok(_) => out.undone.push(t),
            Err(e) => out.failed.push((t, e.to_string())),
        }
    }
    Ok(out)
}

/// "Windows default": set each tweak's values to the Windows defaults from the catalog. A separate
/// action from "Off"; recorded in the history like any change, so it can be undone too.
pub fn reset_to_windows_default_with(
    ids: &[String],
    tweaks: &[TweakDefinition],
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<usize> {
    let _lock = mutation_guard();
    let mut count = 0;
    for id in ids {
        if let Some(t) = tweaks.iter().find(|t| &t.id == id) {
            count += revert_tweak_with(t, ledger, backend)?;
        }
    }
    Ok(count)
}

/// Undo, falling back to the Windows default for tweaks without a recorded value. Kept for
/// callers that ask for exactly that (thermal modes switching tweaks off).
pub fn undo_or_reset_tweaks_by_id_with(
    ids: &[String],
    tweaks: &[TweakDefinition],
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<usize> {
    let _lock = mutation_guard();
    // Undo all recorded rows together in one newest-first order: tweaks of the same batch that
    // changed the same value must not block each other.
    let rows: Vec<LedgerEntry> = ledger
        .get_history()?
        .into_iter()
        .filter(|e| !e.rolled_back && e.is_reversible() && ids.contains(&e.tweak_id))
        .collect();
    let recorded: std::collections::HashSet<String> =
        rows.iter().map(|e| e.tweak_id.clone()).collect();
    let mut count = undo_entries(rows, ledger, backend)?;
    for id in ids.iter().filter(|id| !recorded.contains(*id)) {
        if let Some(t) = tweaks.iter().find(|t| &t.id == id) {
            count += revert_tweak_with(t, ledger, backend)?;
        }
    }
    Ok(count)
}

/// Undo every change the history can still undo, newest first (uninstall: "undo everything
/// first"). One that fails does not keep the others from being undone; the failed ones stay in the
/// history and are named in the error. Returns how many were undone.
pub fn undo_all_with(ledger: &StateLedger, backend: &dyn SystemBackend) -> Result<usize> {
    let _lock = mutation_guard();
    let rows: Vec<LedgerEntry> =
        ledger.get_history()?.into_iter().filter(|e| !e.rolled_back && e.is_reversible()).collect();
    if rows.is_empty() {
        return Ok(0);
    }
    undo_entries(rows, ledger, backend)
}

/// Undo chosen history rows by their ledger ids (the agent's "undo change 42"), newest first and
/// checked together like [`undo_tweaks_by_id_with`]. Rows already undone or that cannot be undone
/// are not touched; their ids are returned with the ids that are not in the history at all.
pub fn undo_changes_by_id_with(
    ledger_ids: &[i64],
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<(usize, Vec<i64>)> {
    let _lock = mutation_guard();
    let rows: Vec<LedgerEntry> = ledger
        .get_history()?
        .into_iter()
        .filter(|e| !e.rolled_back && e.is_reversible() && ledger_ids.contains(&e.id))
        .collect();
    let found: std::collections::HashSet<i64> = rows.iter().map(|e| e.id).collect();
    let skipped = ledger_ids.iter().copied().filter(|id| !found.contains(id)).collect();
    if rows.is_empty() {
        return Ok((0, skipped));
    }
    Ok((undo_entries(rows, ledger, backend)?, skipped))
}

/// Ledger prefix of a [`RegValuePrior`] JSON payload (action kind `RegistryValue`).
pub const PRIOR_PREFIX: &str = "prior:";

/// State of one concrete registry value before WinBlast changed it. Rollback restores exactly
/// this type and these bytes (F-3) and deletes keys WinBlast created once they are empty (F-13).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RegValuePrior {
    pub raw: Option<RegRawSnapshot>,
    /// Topmost key that did not exist before the change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_key: Option<String>,
}

/// Separates the plain original of an entry from the exact values around it.
const PRIORS: &str = "|priors:";

/// One value a change touches besides the state it is named after.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum ExactPrior {
    /// Registry value (hive, path, name); `None` = it did not exist.
    Reg(String, String, String, Option<RegRawSnapshot>),
    /// Power setting (scheme, subgroup, setting, AC, DC).
    Power(String, String, String, u32, u32),
}

/// `original` plus the exact registry values (hive, path, name) and power settings (subgroup,
/// setting) of the active plan as they are now. Undo puts those back byte by byte.
pub fn with_exact_priors(
    original: &str,
    values: &[(&str, String, &str)],
    power: Option<(&str, &str)>,
    backend: &dyn SystemBackend,
) -> String {
    let mut all: Vec<ExactPrior> = values
        .iter()
        .map(|(h, p, n)| {
            ExactPrior::Reg(h.to_string(), p.clone(), n.to_string(), backend.reg_get_raw(h, p, n))
        })
        .collect();
    if let Some((sub, set)) = power {
        if let Ok(scheme) = backend.get_active_power_scheme() {
            if let Ok((ac, dc)) = backend.read_power_setting_index(Some(&scheme), sub, set) {
                all.push(ExactPrior::Power(scheme, sub.into(), set.into(), ac, dc));
            }
        }
    }
    match serde_json::to_string(&all) {
        Ok(json) if !all.is_empty() => format!("{original}{PRIORS}{json}"),
        _ => original.to_string(),
    }
}

/// The plain original of an entry, as shown to the user.
pub fn plain_original(original: &str) -> &str {
    original.split_once(PRIORS).map_or(original, |(plain, _)| plain)
}

fn exact_priors(original: &str) -> Vec<ExactPrior> {
    original
        .split_once(PRIORS)
        .and_then(|(_, json)| serde_json::from_str(json).ok())
        .unwrap_or_default()
}

fn restore_exact_priors(original: &str, backend: &dyn SystemBackend) -> Result<()> {
    for p in exact_priors(original) {
        match p {
            ExactPrior::Reg(hive, path, name, raw) => {
                if backend.reg_get_raw(&hive, &path, &name) != raw {
                    match &raw {
                        Some(raw) => backend.reg_set_raw(&hive, &path, &name, raw)?,
                        None => backend.reg_delete_value_literal(&hive, &path, &name)?,
                    }
                }
            }
            ExactPrior::Power(scheme, sub, set, ac, dc) => {
                backend.write_power_setting_index(Some(&scheme), &sub, &set, Some(ac), Some(dc), false)?;
            }
        }
    }
    Ok(())
}

/// Target state of a registry value change.
#[derive(Debug, Clone, Copy)]
enum RegDesired<'a> {
    Dword(u32),
    Sz { value: &'a str, expand: bool },
    Delete,
}

/// Where a registry value change goes and who asked for it.
#[derive(Debug, Clone, Copy)]
struct RegChange<'a> {
    tweak_id: &'a str,
    /// "" for apply, "Revert:" for a reset to defaults.
    prefix: &'a str,
    hive: &'a str,
    path: &'a str,
    name: &'a str,
    vendor: Option<&'a str>,
}

/// Text of a `REG_SZ` / `REG_EXPAND_SZ` snapshot (UTF-16LE, trailing NULs removed).
fn snapshot_text(raw: &RegRawSnapshot) -> Option<String> {
    let bytes = decode_hex(&raw.hex_bytes).ok()?;
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    let s = String::from_utf16(&units).ok()?;
    Some(s.trim_end_matches('\0').to_string())
}

/// True when the live value already equals the target, so nothing is written or recorded (F-15).
/// A numeric `REG_SZ` counts: the DWORD writer (`write_dword_or_numeric_sz`) keeps such a value
/// a `REG_SZ`, so writing it would leave exactly the same bytes.
fn already_at_target(raw: &Option<RegRawSnapshot>, desired: RegDesired<'_>) -> bool {
    match (raw, desired) {
        (None, RegDesired::Delete) => true,
        (Some(r), RegDesired::Dword(v)) => match r.reg_type {
            4 => decode_hex(&r.hex_bytes)
                .ok()
                .and_then(|b| <[u8; 4]>::try_from(b.as_slice()).ok())
                .is_some_and(|b| u32::from_le_bytes(b) == v),
            1 | 2 => snapshot_text(r).is_some_and(|s| {
                let t = s.trim();
                t.parse::<u32>().ok() == Some(v) || t.parse::<i32>().ok().map(|i| i as u32) == Some(v)
            }),
            _ => false,
        },
        (Some(r), RegDesired::Sz { value, expand }) => {
            r.reg_type == if expand { 2 } else { 1 } && snapshot_text(r).as_deref() == Some(value)
        }
        _ => false,
    }
}

/// The topmost missing key on the way down to `path`, or `None` when `path` exists.
fn first_missing_key(backend: &dyn SystemBackend, hive: &str, path: &str) -> Option<String> {
    if backend.reg_key_exists(hive, path) {
        return None;
    }
    let mut topmost = path.to_string();
    let mut cur = path;
    while let Some((parent, _)) = cur.rsplit_once('\\') {
        if parent.is_empty() || backend.reg_key_exists(hive, parent) {
            break;
        }
        topmost = parent.to_string();
        cur = parent;
    }
    Some(topmost)
}

/// Delete empty keys from `path` upward, stopping after `topmost` (keys WinBlast created).
fn delete_created_keys(backend: &dyn SystemBackend, hive: &str, path: &str, topmost: &str) -> Result<()> {
    let mut cur = path.to_string();
    loop {
        backend.reg_delete_key_if_empty(hive, &cur)?;
        if cur.eq_ignore_ascii_case(topmost) || cur.len() <= topmost.len() {
            return Ok(());
        }
        match cur.rsplit_once('\\') {
            Some((parent, _)) => cur = parent.to_string(),
            None => return Ok(()),
        }
    }
}

/// Change one registry value on every concrete key it resolves to (network adapters, GPU class
/// subkeys), one ledger row per key (F-16). Each row is written **before** the change (F-4); a
/// value already at the target is skipped (F-15). With `absent_is_target`, a missing value
/// counts as already being at the target (Windows reads it as the default). Returns how many
/// values were changed.
fn apply_registry_value(
    change: RegChange<'_>,
    desired: RegDesired<'_>,
    absent_is_target: bool,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
    recorded_ids: &mut Vec<i64>,
) -> Result<usize> {
    let RegChange { tweak_id, prefix, hive, path, name, vendor } = change;
    let delete_mode = matches!(desired, RegDesired::Delete);
    let paths = backend.reg_resolve_paths(hive, path, vendor, delete_mode)?;
    if paths.is_empty() {
        if delete_mode {
            return Ok(0);
        }
        return Err(WinBlastError::Hardware(format!(
            "No target key found for {hive}\\{path} (no matching active adapter)"
        )));
    }
    let new_str = match desired {
        RegDesired::Dword(v) => v.to_string(),
        RegDesired::Sz { value, expand: true } => format!("expand_sz:{value}"),
        RegDesired::Sz { value, expand: false } => format!("sz:{value}"),
        RegDesired::Delete => ABSENT_SENTINEL.to_string(),
    };
    let mut changed = 0usize;
    for p in &paths {
        let raw = backend.reg_get_raw(hive, p, name);
        if already_at_target(&raw, desired) || (absent_is_target && raw.is_none()) {
            continue;
        }
        let created_key = if raw.is_none() && !delete_mode {
            first_missing_key(backend, hive, p)
        } else {
            None
        };
        let prior = RegValuePrior { raw, created_key };
        let action_key = format!("{prefix}RegistryValue:{}", format_pipe_reg_target(hive, p, name));
        let orig = format!("{PRIOR_PREFIX}{}", serde_json::to_string(&prior)?);
        let id = ledger.begin_change(tweak_id, &action_key, &orig, &new_str)?;
        recorded_ids.push(id);
        match desired {
            RegDesired::Dword(v) => backend.reg_set_dword_literal(hive, p, name, v)?,
            RegDesired::Sz { value, expand } => backend.reg_set_string_literal(hive, p, name, value, expand)?,
            RegDesired::Delete => backend.reg_delete_value_literal(hive, p, name)?,
        }
        ledger.commit_change(id)?;
        changed += 1;
    }
    Ok(changed)
}

fn parse_feature_kind(s: &str) -> OptionalFeatureKind {
    if s.eq_ignore_ascii_case("Capability") {
        OptionalFeatureKind::Capability
    } else {
        OptionalFeatureKind::OptionalFeature
    }
}

/// `(words meaning on, words meaning off)` that the apply side records for a flag prior.
type PriorWords = (&'static [&'static str], &'static [&'static str]);
/// Hibernation and USB power saving record `enabled` / `disabled`; older rows used `true` / `false`.
const ENABLED_WORDS: PriorWords = (&["enabled", "true"], &["disabled", "false"]);
/// HAGS, MPO and the MSI flag record a Rust `bool`.
const TRUE_FALSE_WORDS: PriorWords = (&["true"], &["false"]);
/// System protection records `on` / `off`.
const ON_OFF_WORDS: PriorWords = (&["on"], &["off"]);

/// Parse a recorded on/off prior strictly: anything the apply side never writes is refused, so
/// a damaged row cannot switch a setting off (or on) on Undo.
fn parse_prior_flag(kind: &str, s: &str, words: PriorWords) -> Result<bool> {
    let t = s.trim();
    if words.0.iter().any(|w| t.eq_ignore_ascii_case(w)) {
        Ok(true)
    } else if words.1.iter().any(|w| t.eq_ignore_ascii_case(w)) {
        Ok(false)
    } else {
        Err(WinBlastError::Rollback(format!("Malformed {kind} original_value '{s}'")))
    }
}

fn parse_power_indices(s: &str) -> (Option<u32>, Option<u32>) {
    let mut ac = None;
    let mut dc = None;
    for part in s.split(',') {
        if let Some(v) = part.trim().strip_prefix("ac=") {
            ac = v.parse().ok();
        } else if let Some(v) = part.trim().strip_prefix("dc=") {
            dc = v.parse().ok();
        }
    }
    (ac, dc)
}

/// `HKCU` belongs to somebody else than the signed-in user (started with another account's
/// password): changing it would not change what that user sees.
fn ensure_own_hkcu(tweak: &TweakDefinition, backend: &dyn SystemBackend) -> Result<()> {
    if tweak.actions.iter().any(touches_hkcu) && backend.hkcu_is_session_user() == Some(false) {
        return Err(crate::core::error::SettingError::OtherUser.into());
    }
    Ok(())
}

fn touches_hkcu(a: &TweakAction) -> bool {
    let hive = match a {
        TweakAction::RegistryDword { hive, .. }
        | TweakAction::RegistryString { hive, .. }
        | TweakAction::RegistryDelete { hive, .. }
        | TweakAction::RegistryDeleteTree { hive, .. }
        | TweakAction::RegistryBinaryBit { hive, .. } => hive,
        _ => return false,
    };
    let h = hive.trim();
    h.eq_ignore_ascii_case("HKCU") || h.eq_ignore_ascii_case("HKEY_CURRENT_USER")
}

fn ensure_tweak_compatible(tweak: &TweakDefinition, backend: &dyn SystemBackend) -> Result<()> {
    ensure_own_hkcu(tweak, backend)?;
    let os = backend.detect_os()?;
    if !tweak.is_compatible(os.build_number, &os.edition) {
        return Err(WinBlastError::OsIncompatible(format!(
            "Tweak '{}' is not compatible with Windows build {} ({})",
            tweak.id, os.build_number, os.edition
        )));
    }
    if tweak.gpu_vendor.is_some() {
        let vendors: Vec<_> = backend
            .detect_gpus()
            .into_iter()
            .map(|g| g.vendor)
            .collect();
        if !tweak.is_gpu_vendor_compatible(&vendors) {
            return Err(WinBlastError::Hardware(format!(
                "Tweak '{}' requires a {} GPU",
                tweak.id,
                tweak.gpu_vendor.as_deref().unwrap_or("compatible")
            )));
        }
    }
    Ok(())
}

fn rollback_recorded_ids(
    recorded_ids: Vec<i64>,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) {
    if recorded_ids.is_empty() {
        return;
    }
    if let Ok(history) = ledger.get_history() {
        for id in recorded_ids.into_iter().rev() {
            if let Some(entry) = history.iter().find(|e| e.id == id && !e.rolled_back) {
                if let Err(e) = rollback_entry_unchecked(entry, ledger, backend) {
                    tracing::warn!("compensating rollback of ledger entry {id} failed: {e}");
                }
            }
            // The write-ahead row is settled either way (rolled back, or kept as undoable): it
            // must not be reported as "interrupted" at the next start.
            if let Err(e) = ledger.commit_change(id) {
                tracing::warn!("ledger commit of compensated entry {id} failed: {e}");
            }
        }
    }
}

struct CompositeKeyMeta<'a> {
    hive: &'a str,
    path: &'a str,
    name: &'a str,
    entry_key: &'a str,
    pair_separator: &'a str,
    kv_separator: &'a str,
    trailing_separator: bool,
    vendor_ref: Option<&'a str>,
}

fn format_composite_action_key(prefix: &str, meta_in: CompositeKeyMeta<'_>) -> String {
    let mut meta = format!(
        "{}#{}|sep={}|kv={}|trail={}",
        format_pipe_reg_target(meta_in.hive, meta_in.path, meta_in.name),
        escape_pipe(meta_in.entry_key),
        escape_pipe(meta_in.pair_separator),
        escape_pipe(meta_in.kv_separator),
        meta_in.trailing_separator as u8
    );
    if let Some(v) = meta_in.vendor_ref.filter(|v| !v.trim().is_empty()) {
        meta.push_str(&format!("|vendor={}", escape_pipe(v)));
    }
    format!("{}CompositeStringKey:{}", prefix, meta)
}

/// Internal helper to execute a single list of actions atomically for a tweak.
/// If any mutation fails, already-committed actions in this slice are rolled back immediately.
fn apply_action_slice_with(
    tweak: &TweakDefinition,
    actions: &[TweakAction],
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<usize> {
    let mut recorded_ids: Vec<i64> = Vec::with_capacity(actions.len());
    let vendor_ref = tweak.gpu_vendor.as_deref();

    let res: Result<usize> = (|| {
        let mut applied = 0usize;
        let mut skipped_power = 0usize;
        let mut last_power_err: Option<WinBlastError> = None;
        for action in actions {
            match action {
                TweakAction::RegistryDword {
                    hive,
                    path,
                    name,
                    optimized_value,
                    only_if_key_exists,
                    ..
                } => {
                    if *only_if_key_exists
                        && !crate::scanner::key_present(backend, hive, path, vendor_ref)
                    {
                        continue;
                    }
                    applied += apply_registry_value(
                        RegChange { tweak_id: &tweak.id, prefix: "", hive, path, name, vendor: vendor_ref },
                        RegDesired::Dword(*optimized_value),
                        false,
                        ledger,
                        backend,
                        &mut recorded_ids,
                    )?;
                }
                TweakAction::RegistryString {
                    hive,
                    path,
                    name,
                    optimized_value,
                    expand_sz,
                    ..
                } => {
                    let desired = if optimized_value == ABSENT_SENTINEL {
                        RegDesired::Delete
                    } else {
                        RegDesired::Sz { value: optimized_value, expand: *expand_sz }
                    };
                    applied += apply_registry_value(
                        RegChange { tweak_id: &tweak.id, prefix: "", hive, path, name, vendor: vendor_ref },
                        desired,
                        false,
                        ledger,
                        backend,
                        &mut recorded_ids,
                    )?;
                }
                TweakAction::RegistryDelete { hive, path, name } => {
                    let Some(snap) = backend.reg_get_raw(hive, path, name) else {
                        continue; // already absent (F-15)
                    };
                    let orig_str = serde_json::to_string(&snap)?;
                    let action_key = format!(
                        "RegistryDelete:{}",
                        format_pipe_reg_target(hive, path, name)
                    );
                    let id =
                        ledger.begin_change(&tweak.id, &action_key, &orig_str, ABSENT_SENTINEL)?;
                    recorded_ids.push(id);
                    backend.reg_delete_value(hive, path, name)?;
                    ledger.commit_change(id)?;
                    applied += 1;
                }
                TweakAction::RegistryDeleteTree { hive, path } => {
                    let Some(tree) = backend.reg_snapshot_tree(hive, path)? else {
                        continue; // already absent (F-15)
                    };
                    let orig_str = serde_json::to_string(&tree)?;
                    let action_key =
                        format!("RegistryDeleteTree:{}\\{}", hive.trim(), escape_pipe(path));
                    let id =
                        ledger.begin_change(&tweak.id, &action_key, &orig_str, ABSENT_SENTINEL)?;
                    recorded_ids.push(id);
                    backend.reg_delete_tree(hive, path)?;
                    ledger.commit_change(id)?;
                    applied += 1;
                }
                TweakAction::RegistryBinaryBit {
                    hive,
                    path,
                    name,
                    byte_index,
                    min_length,
                    bit_mask,
                    optimized_bits,
                    create_if_missing,
                    default_full_hex,
                    ..
                } => {
                    let req = (*min_length).max(*byte_index + 1);
                    let existing = backend.reg_get_binary(hive, path, name);
                    let (orig_masked, mut bytes) = match existing {
                        Some(b) => {
                            if b.len() < req {
                                return Err(WinBlastError::TweakFailed(format!(
                                    "Binary value {}\\{}\\{} shorter than {} bytes (len={})",
                                    hive,
                                    path,
                                    name,
                                    req,
                                    b.len()
                                )));
                            }
                            let orig = format!("{}|{}", bit_mask, b[*byte_index] & *bit_mask);
                            (orig, b)
                        }
                        None => {
                            if *create_if_missing {
                                if let Some(hex_tpl) = default_full_hex {
                                    let decoded = decode_hex(hex_tpl)?;
                                    if decoded.len() < req {
                                        return Err(WinBlastError::invalid_input(
                                            "default_full_hex shorter than min_length",
                                        ));
                                    }
                                    (ABSENT_SENTINEL.to_string(), decoded)
                                } else {
                                    return Err(WinBlastError::invalid_input(
                                        "Missing default_full_hex template for absent binary value",
                                    ));
                                }
                            } else {
                                return Err(WinBlastError::TweakFailed(format!(
                                    "Binary value {}\\{}\\{} absent; length guard prevented corruption",
                                    hive, path, name
                                )));
                            }
                        }
                    };
                    bytes[*byte_index] =
                        (bytes[*byte_index] & !bit_mask) | (optimized_bits & bit_mask);
                    let new_masked = format!("{}|{}", bit_mask, bytes[*byte_index] & *bit_mask);
                    if orig_masked == new_masked {
                        continue; // already at target (F-15)
                    }
                    let action_key = format!(
                        "RegistryBinaryBit:{}|{}",
                        format_pipe_reg_target(hive, path, name),
                        byte_index
                    );
                    let id =
                        ledger.begin_change(&tweak.id, &action_key, &orig_masked, &new_masked)?;
                    recorded_ids.push(id);
                    backend.reg_set_binary(hive, path, name, &bytes)?;
                    ledger.commit_change(id)?;
                    applied += 1;
                }
                TweakAction::CompositeStringKey {
                    hive,
                    path,
                    name,
                    entry_key,
                    optimized_entry_value,
                    pair_separator,
                    kv_separator,
                    trailing_separator,
                    ..
                } => {
                    let existing = backend.reg_get_string(hive, path, name, vendor_ref);
                    let (merged, prev_entry) = merge_composite_pair(
                        existing.as_ref().map(|s| s.value.as_str()),
                        entry_key,
                        optimized_entry_value,
                        pair_separator,
                        kv_separator,
                        *trailing_separator,
                    );
                    let orig_str = match (&existing, &prev_entry) {
                        (None, _) => VAL_ABSENT_SENTINEL.to_string(),
                        (Some(_), None) => SUBKEY_ABSENT_SENTINEL.to_string(),
                        (Some(_), Some(v)) => format!("entry:{}", v),
                    };
                    let new_str = if optimized_entry_value == ABSENT_SENTINEL {
                        SUBKEY_ABSENT_SENTINEL.to_string()
                    } else {
                        format!("entry:{}", optimized_entry_value)
                    };
                    if existing.as_ref().map(|s| s.value.as_str()) == Some(merged.as_str())
                        || (existing.is_none() && optimized_entry_value == ABSENT_SENTINEL)
                    {
                        continue; // already at target (F-15)
                    }
                    let action_key = format_composite_action_key(
                        "",
                        CompositeKeyMeta {
                            hive,
                            path,
                            name,
                            entry_key,
                            pair_separator,
                            kv_separator,
                            trailing_separator: *trailing_separator,
                            vendor_ref,
                        },
                    );
                    let id = ledger.begin_change(&tweak.id, &action_key, &orig_str, &new_str)?;
                    recorded_ids.push(id);
                    if merged.is_empty() && optimized_entry_value == ABSENT_SENTINEL {
                        backend.reg_delete_value_for_vendor(hive, path, name, vendor_ref)?;
                    } else {
                        backend.reg_set_string(hive, path, name, &merged, false, vendor_ref)?;
                    }
                    ledger.commit_change(id)?;
                    applied += 1;
                }
                TweakAction::RegistryDynamicDword {
                    hive,
                    path,
                    name,
                    formula,
                    ..
                } => {
                    if !crate::scanner::dynamic_dword_input_available(backend, *formula) {
                        return Err(WinBlastError::TweakFailed(format!(
                            "{name}: the hardware value this setting is computed from ({formula:?}) could not be read; refusing to write a guessed value"
                        )));
                    }
                    let target = crate::scanner::resolve_dynamic_dword(backend, *formula);
                    applied += apply_registry_value(
                        RegChange { tweak_id: &tweak.id, prefix: "", hive, path, name, vendor: None },
                        RegDesired::Dword(target),
                        false,
                        ledger,
                        backend,
                        &mut recorded_ids,
                    )?;
                }
                TweakAction::PowerCfgSetting {
                    subgroup_guid,
                    setting_guid,
                    scheme_guid,
                    optimized_ac,
                    optimized_dc,
                    scope,
                    unhide_attribute,
                    ..
                } => {
                    let resolved_scheme = match scheme_guid {
                        Some(s) if !s.trim().is_empty() => {
                            crate::hardware::power::normalize_guid_str(s)
                        }
                        _ => backend.get_active_power_scheme()?,
                    };
                    // Exact per-side priors: a side that cannot be read is never filled from the
                    // other side, so the undo record only ever holds real original values.
                    let prior = match backend.read_power_setting_exact(
                        Some(&resolved_scheme),
                        subgroup_guid,
                        setting_guid,
                    ) {
                        Ok(pair) => pair,
                        Err(e) if is_unsupported_power_guid_error(&e) => {
                            tracing::warn!(
                                "Skipping unsupported power setting {}/{}: {}",
                                subgroup_guid,
                                setting_guid,
                                e
                            );
                            skipped_power += 1;
                            last_power_err = Some(e);
                            continue;
                        }
                        Err(e) => return Err(e),
                    };
                    let plan = crate::hardware::power::PowerSidePlan::new(
                        matches!(scope, PowerTargetScope::AcOnly | PowerTargetScope::AcAndDc)
                            .then_some(*optimized_ac),
                        matches!(scope, PowerTargetScope::DcOnly | PowerTargetScope::AcAndDc)
                            .then_some(*optimized_dc),
                        prior,
                    );
                    if plan.is_empty() {
                        let e = WinBlastError::Hardware(format!(
                            "Power setting {subgroup_guid}/{setting_guid}: the current value could not be read, so it was not changed"
                        ));
                        tracing::warn!("{e}");
                        skipped_power += 1;
                        last_power_err = Some(e);
                        continue;
                    }
                    if plan.dropped {
                        tracing::warn!(
                            "Power setting {}/{}: one side could not be read and is left unchanged",
                            subgroup_guid,
                            setting_guid
                        );
                    }
                    if plan.already_at_target() {
                        continue; // already at target (F-15)
                    }
                    let (ac_opt, dc_opt) = (plan.write_ac, plan.write_dc);
                    let action_key = format!(
                        "PowerCfgSetting:{}|{}|{}",
                        resolved_scheme,
                        crate::hardware::power::normalize_guid_str(subgroup_guid),
                        crate::hardware::power::normalize_guid_str(setting_guid)
                    );
                    let mut original = plan.original_text();
                    if *unhide_attribute {
                        let key = format!(
                            "SYSTEM\\CurrentControlSet\\Control\\Power\\PowerSettings\\{}\\{}",
                            crate::hardware::power::normalize_guid_str(subgroup_guid),
                            crate::hardware::power::normalize_guid_str(setting_guid)
                        );
                        original = with_exact_priors(&original, &[("HKLM", key, "Attributes")], None, backend);
                    }
                    let id = ledger.begin_change(
                        &tweak.id,
                        &action_key,
                        &original,
                        &plan.target_text(),
                    )?;
                    recorded_ids.push(id);
                    if let Err(e) = backend.write_power_setting_index(
                        Some(&resolved_scheme),
                        subgroup_guid,
                        setting_guid,
                        ac_opt,
                        dc_opt,
                        *unhide_attribute,
                    ) {
                        if is_unsupported_power_guid_error(&e) {
                            tracing::warn!(
                                "Skipping unsupported power setting write {}/{}: {}",
                                subgroup_guid,
                                setting_guid,
                                e
                            );
                            // One side may have been written before the other was refused.
                            let _ = backend.write_power_setting_index(
                                Some(&resolved_scheme),
                                subgroup_guid,
                                setting_guid,
                                plan.prior_ac,
                                None,
                                false,
                            );
                            recorded_ids.pop();
                            ledger.discard_change(id)?;
                            skipped_power += 1;
                            last_power_err = Some(e);
                            continue;
                        }
                        return Err(e);
                    }
                    ledger.commit_change(id)?;
                    applied += 1;
                }
                TweakAction::ServiceState {
                    service_name,
                    target_start_type,
                    ..
                } => {
                    let prev = backend.get_service_start_type(service_name);
                    let prev_delayed = if prev == Some(2) {
                        backend
                            .reg_get_dword(
                                "HKLM",
                                &format!(
                                    "SYSTEM\\CurrentControlSet\\Services\\{}",
                                    service_name.trim()
                                ),
                                "DelayedAutostart",
                            )
                            .unwrap_or(0)
                    } else {
                        0
                    };
                    if prev == Some(*target_start_type) {
                        continue; // already at target (F-15)
                    }
                    if prev.is_none() {
                        // "Could not read" is not "not installed": nothing is changed or recorded.
                        if let crate::scanner::service_scanner::ServiceStart::Unreadable(e) =
                            backend.probe_service_start(service_name)
                        {
                            return Err(WinBlastError::TweakFailed(format!(
                                "Service {}: the start type could not be read ({e}), so it was not changed",
                                service_name.trim()
                            )));
                        }
                    }
                    if prev.is_none() && matches!(*target_start_type, 3 | 4) {
                        continue; // not installed: nothing to switch off
                    }
                    let action_key = format!("ServiceState:{}", service_name);
                    let orig_str = match prev {
                        Some(2) if prev_delayed == 1 => "2|delayed=1".to_string(),
                        Some(v) => v.to_string(),
                        None => ABSENT_SENTINEL.to_string(),
                    };
                    let id = ledger.begin_change(
                        &tweak.id,
                        &action_key,
                        &orig_str,
                        &target_start_type.to_string(),
                    )?;
                    recorded_ids.push(id);
                    backend.set_service_start_type(service_name, *target_start_type)?;
                    ledger.commit_change(id)?;
                    applied += 1;
                }
                TweakAction::ScheduledTask { task_path, enable } => {
                    let prev = backend.get_task_enabled(task_path);
                    if prev == Some(*enable) {
                        continue; // already at target (F-15)
                    }
                    if prev.is_none() && !*enable {
                        continue; // not there: nothing to switch off
                    }
                    let action_key = format!("ScheduledTask:{}", task_path);
                    let orig_str = prev
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| ABSENT_SENTINEL.to_string());
                    let id = ledger.begin_change(
                        &tweak.id,
                        &action_key,
                        &orig_str,
                        &enable.to_string(),
                    )?;
                    recorded_ids.push(id);
                    backend.set_scheduled_task_enabled(task_path, *enable)?;
                    ledger.commit_change(id)?;
                    applied += 1;
                }
                TweakAction::AppXPackage { package_family } => {
                    let action_key = format!("AppXPackage:{}", package_family);
                    let id =
                        ledger.begin_change(&tweak.id, &action_key, "installed", "removed")?;
                    match backend.remove_appx_package(package_family) {
                        Ok(()) => {
                            recorded_ids.push(id);
                            ledger.commit_change(id)?;
                            applied += 1;
                        }
                        Err(WinBlastError::NotInstalled(why)) => {
                            // Nothing was removed: not an applied change and not in the history.
                            tracing::info!("AppX {package_family} skipped: {why}");
                            ledger.discard_change(id)?;
                        }
                        Err(e) => {
                            // Irreversible: undo cannot restore it, and the history must not
                            // show a removal that may not have happened (as record_then_change).
                            if let Err(de) = ledger.discard_change(id) {
                                tracing::warn!("ledger discard of entry {id} failed: {de}");
                            }
                            return Err(e);
                        }
                    }
                }
                TweakAction::WindowsFeature {
                    feature_name,
                    kind,
                    enable,
                } => {
                    let feats = backend.list_optional_features()?;
                    let req_prefix = feature_name
                        .split_once("~~~~")
                        .map(|(p, _)| p)
                        .unwrap_or(feature_name);
                    let found = feats
                        .iter()
                        .find(|f| {
                            f.name.eq_ignore_ascii_case(feature_name)
                                || f.name
                                    .split_once("~~~~")
                                    .map(|(p, _)| p)
                                    .unwrap_or(&f.name)
                                    .eq_ignore_ascii_case(req_prefix)
                        })
                        .map(|f| {
                            matches!(
                                f.state,
                                crate::core::risk::FeatureInstallState::Enabled
                                    | crate::core::risk::FeatureInstallState::EnablePending
                            )
                        });
                    let prev_enabled = match found {
                        Some(v) => v,
                        // Not listed: nothing to switch off, and no known prior to record.
                        None if !*enable => continue,
                        None => {
                            return Err(WinBlastError::TweakFailed(format!(
                                "Windows feature {feature_name}: its current state could not be read, so it was not changed"
                            )))
                        }
                    };
                    if prev_enabled == *enable {
                        continue; // already at target (F-15)
                    }
                    let action_key =
                        format!("WindowsFeature:{:?}|{}", kind, escape_pipe(feature_name));
                    let id = ledger.begin_change(
                        &tweak.id,
                        &action_key,
                        &prev_enabled.to_string(),
                        &enable.to_string(),
                    )?;
                    recorded_ids.push(id);
                    backend.set_optional_feature(feature_name, *kind, *enable)?;
                    ledger.commit_change(id)?;
                    applied += 1;
                }
            }
        }
        // Fail only when every action was an unsupported power setting; "already at target"
        // skips (F-15) also leave applied == 0 and are a success.
        if applied == 0 && skipped_power > 0 && skipped_power == actions.len() {
            if let Some(err) = last_power_err {
                return Err(err);
            }
        }
        Ok(applied)
    })();

    if let Err(err) = res {
        rollback_recorded_ids(recorded_ids, ledger, backend);
        return Err(err);
    }

    res
}

/// Apply a single tweak definition using an explicit `SystemBackend`, recording exact pre-change
/// states in the ledger. Supports multi-strategy execution: if the primary actions fail,
/// it rolls back partial mutations and sequentially attempts each defined fallback strategy.
pub fn apply_tweak_with(
    tweak: &TweakDefinition,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<usize> {
    let _lock = mutation_guard();
    ensure_tweak_compatible(tweak, backend)?;

    // 1. Attempt Primary strategy
    match apply_action_slice_with(tweak, &tweak.actions, ledger, backend) {
        Ok(count) => Ok(count),
        Err(primary_err) => {
            if tweak.fallbacks.is_empty() {
                return Err(primary_err);
            }

            tracing::warn!(
                "Primary actions for tweak '{}' failed: {}. Attempting {} fallback strategies...",
                tweak.id,
                primary_err,
                tweak.fallbacks.len()
            );

            // 2. Attempt Fallbacks sequentially
            for (idx, fallback_actions) in tweak.fallbacks.iter().enumerate() {
                match apply_action_slice_with(tweak, fallback_actions, ledger, backend) {
                    Ok(count) => {
                        tracing::info!(
                            "Fallback strategy #{} succeeded for tweak '{}' ({} actions applied).",
                            idx + 1,
                            tweak.id,
                            count
                        );
                        return Ok(count);
                    }
                    Err(fallback_err) => {
                        tracing::warn!(
                            "Fallback strategy #{} failed for tweak '{}': {}",
                            idx + 1,
                            tweak.id,
                            fallback_err
                        );
                    }
                }
            }

            // All fallback strategies exhausted; return the original primary error
            Err(primary_err)
        }
    }
}

/// What happened to one tweak of a batch.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TweakOutcome {
    /// Changed. `verified` = reading it back from Windows shows the new state.
    Applied { actions: usize, verified: bool },
    /// Already as wanted: nothing was written.
    Unchanged,
    /// Not changed, with the reason. Earlier and later tweaks of the batch are not affected.
    Failed(String),
    /// Left out because it conflicts with another selected tweak.
    Conflict,
}

/// Result of [`apply_batch_with`]: one line per requested tweak, in the order they ran.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct BatchReport {
    /// Ledger batch id shared by every change of this batch.
    pub batch_id: String,
    pub results: Vec<(String, TweakOutcome)>,
}

impl BatchReport {
    pub fn count(&self, f: impl Fn(&TweakOutcome) -> bool) -> usize {
        self.results.iter().filter(|(_, o)| f(o)).count()
    }

    pub fn applied(&self) -> usize {
        self.count(|o| matches!(o, TweakOutcome::Applied { .. }))
    }

    pub fn failed(&self) -> Vec<(&str, &str)> {
        self.results
            .iter()
            .filter_map(|(id, o)| match o {
                TweakOutcome::Failed(why) => Some((id.as_str(), why.as_str())),
                _ => None,
            })
            .collect()
    }

    /// Applied tweaks whose new state Windows did not confirm when read back.
    pub fn unverified(&self) -> Vec<&str> {
        self.results
            .iter()
            .filter(|(_, o)| matches!(o, TweakOutcome::Applied { verified: false, .. }))
            .map(|(id, _)| id.as_str())
            .collect()
    }

    pub fn total_actions(&self) -> usize {
        self.results
            .iter()
            .map(|(_, o)| match o {
                TweakOutcome::Applied { actions, .. } => *actions,
                _ => 0,
            })
            .sum()
    }
}

/// Apply one tweak of a batch and read it back: the scan must show it as optimized. The result is
/// written to each ledger row the tweak added.
fn apply_and_verify(
    tweak: &TweakDefinition,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
    os: Option<&crate::core::os_detect::WindowsInfo>,
) -> TweakOutcome {
    use crate::backup::state_ledger::Readback;
    let first_new = ledger.last_id().unwrap_or(0) + 1;
    match apply_tweak_with(tweak, ledger, backend) {
        Ok(0) => TweakOutcome::Unchanged,
        Ok(actions) => {
            let (build, edition) = os.map_or((0, "Pro"), |o| (o.build_number, o.edition.as_str()));
            let scan = crate::scanner::scan_single_tweak_with(backend, tweak, build, edition);
            let verified = scan.current_state == crate::scanner::TweakState::AlreadyOptimized;
            let readback = if verified {
                Readback::Matches
            } else {
                Readback::Differs(format!("{:?}: {}", scan.current_state, scan.status_detail))
            };
            let mut ids = Vec::new();
            let _ = ledger.for_each_history_by_tweak(&tweak.id, |v| {
                if v.id >= first_new {
                    ids.push(v.id);
                    true
                } else {
                    false
                }
            });
            for id in ids {
                if let Err(e) = ledger.set_readback(id, &readback) {
                    tracing::warn!("read-back of {} not recorded: {e}", tweak.id);
                }
            }
            TweakOutcome::Applied { actions, verified }
        }
        Err(e) => TweakOutcome::Failed(e.to_string()),
    }
}

/// Apply multiple tweaks by ID using an explicit `SystemBackend`; stops at the first failure.
/// Prefer [`apply_batch_with`], which goes on and reports every tweak.
pub fn apply_tweaks_by_id_with(
    tweak_ids: &[String],
    all_tweaks: &[TweakDefinition],
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<usize> {
    let report = apply_batch_with(tweak_ids, all_tweaks, ledger, backend);
    match report.failed().first() {
        Some((id, why)) => Err(WinBlastError::TweakFailed(format!("{id}: {why}"))),
        None => Ok(report.total_actions()),
    }
}

/// Apply several tweaks as one batch. Uses `DijkstraScheduler` for the order and `RavenEngine` to
/// leave out conflicting tweaks. A failing tweak no longer stops the rest: every tweak gets its own
/// outcome, and each applied one is read back. All changes share one ledger batch id.
pub fn apply_batch_with(
    tweak_ids: &[String],
    all_tweaks: &[TweakDefinition],
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> BatchReport {
    let (batch_id, results) = StateLedger::in_batch(|| apply_batch_inner(tweak_ids, all_tweaks, ledger, backend));
    BatchReport { batch_id, results }
}

fn apply_batch_inner(
    tweak_ids: &[String],
    all_tweaks: &[TweakDefinition],
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Vec<(String, TweakOutcome)> {
    let _lock = mutation_guard();
    if tweak_ids.is_empty() {
        return Vec::new();
    }

    // Automated pre-flight VSS restore point check (within last 24 hours)
    if let Err(e) = backend.ensure_preflight_restore_point("WinBlast Pre-Optimization Checkpoint") {
        tracing::warn!(
            "Pre-flight system restore point check/creation skipped or failed: {}",
            e
        );
    }

    // 1. Check for mutual conflicts via Raven engine
    let raven = crate::graph::raven::RavenEngine::default();
    let wanted: std::collections::HashSet<&str> = tweak_ids.iter().map(String::as_str).collect();
    let by_id: std::collections::HashMap<&str, &TweakDefinition> =
        all_tweaks.iter().map(|t| (t.id.as_str(), t)).collect();
    let candidates: Vec<crate::graph::raven::TweakCriteria> = all_tweaks
        .iter()
        .filter(|t| wanted.contains(t.id.as_str()))
        .map(|t| {
            let stab_score = match t.valuation.stability_risk {
                crate::core::risk::RiskLevel::Safe => 0.0,
                crate::core::risk::RiskLevel::Low => 2.5,
                crate::core::risk::RiskLevel::Moderate => 5.0,
                crate::core::risk::RiskLevel::High => 8.5,
                crate::core::risk::RiskLevel::Extreme => 10.0,
            };
            let rev_score = match t.valuation.reversibility {
                crate::core::risk::Reversibility::Instant => 10.0,
                crate::core::risk::Reversibility::RequiresLogoff => 7.0,
                crate::core::risk::Reversibility::RequiresReboot => 4.0,
                crate::core::risk::Reversibility::RequiresPackageReinstall => 2.0,
            };
            crate::graph::raven::TweakCriteria {
                id: t.id.clone(),
                title: t.title.clone(),
                performance_gain: t.valuation.performance_gain as f32,
                privacy_gain: t.valuation.privacy_gain as f32,
                stability_risk: stab_score,
                reversibility_score: rev_score,
                conflicts_with: t.conflicts_with.clone(),
            }
        })
        .collect();

    let (active_ids, _conflicts) = raven.resolve_conflicts(&candidates);

    // 2. Schedule execution sequence via Dijkstra shortest-path / topological scheduler
    let scheduler = crate::graph::dijkstra::DijkstraScheduler::new();
    let tweak_tuples = all_tweaks.iter().map(|t| {
        let requires_reboot =
            t.valuation.reversibility == crate::core::risk::Reversibility::RequiresReboot;
        let touches_services = t
            .actions
            .iter()
            .any(|a| matches!(a, TweakAction::ServiceState { .. }));
        (
            t.id.as_str(),
            t.prerequisites.as_slice(),
            requires_reboot,
            touches_services,
        )
    });

    let execution_order = scheduler.schedule_execution(tweak_tuples, &active_ids);

    // 3. Apply in scheduled order; one tweak's failure does not stop the others.
    let os = backend.detect_os().ok();
    let mut results: Vec<(String, TweakOutcome)> = Vec::new();
    let mut done = std::collections::HashSet::new();
    let order = execution_order.steps.iter().map(|s| s.tweak_id.clone()).chain(active_ids.iter().cloned());
    for id in order {
        if !done.insert(id.clone()) {
            continue;
        }
        if let Some(tweak) = by_id.get(id.as_str()) {
            results.push((id, apply_and_verify(tweak, ledger, backend, os.as_ref())));
        }
    }
    // Requested but left out by the conflict check, and ids not in the catalog.
    for id in tweak_ids {
        if done.contains(id) {
            continue;
        }
        let outcome = if by_id.contains_key(id.as_str()) {
            TweakOutcome::Conflict
        } else {
            TweakOutcome::Failed("not in the catalog".into())
        };
        done.insert(id.clone());
        results.push((id.clone(), outcome));
    }
    results
}

/// Revert a single tweak definition back to Windows defaults using an explicit `SystemBackend`.
/// If action `k > 0` fails, already-committed revert mutations `0..k` are rolled back atomically.
pub fn revert_tweak_with(
    tweak: &TweakDefinition,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<usize> {
    let _lock = mutation_guard();
    ensure_tweak_compatible(tweak, backend)?;
    let mut recorded_ids: Vec<i64> = Vec::with_capacity(tweak.actions.len());
    let mut consumed_prior_ids: Vec<i64> = Vec::new();
    let vendor_ref = tweak.gpu_vendor.as_deref();

    let res: Result<usize> = (|| {
        let mut reverted = 0usize;
        let mut skipped_power = 0usize;
        let mut last_power_err: Option<WinBlastError> = None;

        for action in &tweak.actions {
            match action {
                TweakAction::RegistryDword {
                    hive,
                    path,
                    name,
                    default_value,
                    only_if_key_exists,
                    absent_is_default,
                    ..
                } => {
                    if *only_if_key_exists
                        && !crate::scanner::key_present(backend, hive, path, vendor_ref)
                    {
                        continue;
                    }
                    // An absent value already reads as the Windows default (scanner rule), so
                    // a reset never creates keys or policies that did not exist (F-6).
                    reverted += apply_registry_value(
                        RegChange { tweak_id: &tweak.id, prefix: "Revert:", hive, path, name, vendor: vendor_ref },
                        if *absent_is_default { RegDesired::Delete } else { RegDesired::Dword(*default_value) },
                        true,
                        ledger,
                        backend,
                        &mut recorded_ids,
                    )?;
                }
                TweakAction::RegistryString {
                    hive,
                    path,
                    name,
                    default_value,
                    expand_sz,
                    absent_is_default,
                    ..
                } => {
                    let desired = if *absent_is_default || default_value == ABSENT_SENTINEL {
                        RegDesired::Delete
                    } else {
                        RegDesired::Sz { value: default_value, expand: *expand_sz }
                    };
                    reverted += apply_registry_value(
                        RegChange { tweak_id: &tweak.id, prefix: "Revert:", hive, path, name, vendor: vendor_ref },
                        desired,
                        *absent_is_default,
                        ledger,
                        backend,
                        &mut recorded_ids,
                    )?;
                }
                TweakAction::RegistryDelete { hive, path, name } => {
                    let action_key = format!(
                        "RegistryDelete:{}",
                        format_pipe_reg_target(hive, path, name)
                    );
                    let history = ledger.get_history()?;
                    if let Some(prior) = history.iter().find(|e| {
                        e.tweak_id == tweak.id && e.action_type == action_key && !e.rolled_back
                    }) {
                        let snap: Option<RegRawSnapshot> = if prior.original_value != ABSENT_SENTINEL {
                            Some(serde_json::from_str(&prior.original_value)?)
                        } else {
                            None
                        };
                        let id = ledger.begin_change(
                            &tweak.id,
                            &format!("Revert:{}", action_key),
                            ABSENT_SENTINEL,
                            &prior.original_value,
                        )?;
                        recorded_ids.push(id);
                        if let Some(snap) = snap {
                            backend.reg_set_raw(hive, path, name, &snap)?;
                        }
                        ledger.commit_change(id)?;
                        consumed_prior_ids.push(prior.id);
                        reverted += 1;
                    }
                }
                TweakAction::RegistryDeleteTree { hive, path } => {
                    let action_key =
                        format!("RegistryDeleteTree:{}\\{}", hive.trim(), escape_pipe(path));
                    let history = ledger.get_history()?;
                    if let Some(prior) = history.iter().find(|e| {
                        e.tweak_id == tweak.id && e.action_type == action_key && !e.rolled_back
                    }) {
                        let tree: Option<RegTreeSnapshot> = if prior.original_value != ABSENT_SENTINEL {
                            Some(serde_json::from_str(&prior.original_value)?)
                        } else {
                            None
                        };
                        let id = ledger.begin_change(
                            &tweak.id,
                            &format!("Revert:{}", action_key),
                            ABSENT_SENTINEL,
                            &prior.original_value,
                        )?;
                        recorded_ids.push(id);
                        if let Some(tree) = tree {
                            backend.reg_restore_tree(hive, path, &tree)?;
                        }
                        ledger.commit_change(id)?;
                        consumed_prior_ids.push(prior.id);
                        reverted += 1;
                    }
                }
                TweakAction::RegistryBinaryBit {
                    hive,
                    path,
                    name,
                    byte_index,
                    min_length,
                    bit_mask,
                    default_bits,
                    create_if_missing,
                    default_full_hex,
                    ..
                } => {
                    let req = (*min_length).max(*byte_index + 1);
                    let (cur_masked, mut bytes) = match backend.reg_get_binary(hive, path, name) {
                        Some(b) => {
                            if b.len() < req {
                                return Err(WinBlastError::TweakFailed(format!(
                                    "Binary value {}\\{}\\{} shorter than {} bytes (len={})",
                                    hive,
                                    path,
                                    name,
                                    req,
                                    b.len()
                                )));
                            }
                            let cur = format!("{}|{}", bit_mask, b[*byte_index] & *bit_mask);
                            (cur, b)
                        }
                        None => {
                            if *create_if_missing {
                                if let Some(hex_tpl) = default_full_hex {
                                    let decoded = decode_hex(hex_tpl)?;
                                    if decoded.len() < req {
                                        return Err(WinBlastError::invalid_input(
                                            "default_full_hex shorter than min_length",
                                        ));
                                    }
                                    (ABSENT_SENTINEL.to_string(), decoded)
                                } else {
                                    return Err(WinBlastError::invalid_input(
                                        "Missing default_full_hex template for absent binary value",
                                    ));
                                }
                            } else {
                                return Err(WinBlastError::TweakFailed(format!(
                                    "Binary value {}\\{}\\{} absent; length guard prevented corruption",
                                    hive, path, name
                                )));
                            }
                        }
                    };
                    bytes[*byte_index] =
                        (bytes[*byte_index] & !bit_mask) | (default_bits & bit_mask);
                    let new_masked = format!("{}|{}", bit_mask, bytes[*byte_index] & *bit_mask);
                    let action_key = format!(
                        "RegistryBinaryBit:{}|{}",
                        format_pipe_reg_target(hive, path, name),
                        byte_index
                    );
                    let id = ledger.begin_change(
                        &tweak.id,
                        &format!("Revert:{}", action_key),
                        &cur_masked,
                        &new_masked,
                    )?;
                    recorded_ids.push(id);
                    backend.reg_set_binary(hive, path, name, &bytes)?;
                    ledger.commit_change(id)?;
                    reverted += 1;
                }
                TweakAction::CompositeStringKey {
                    hive,
                    path,
                    name,
                    entry_key,
                    default_entry_value,
                    pair_separator,
                    kv_separator,
                    trailing_separator,
                    ..
                } => {
                    let existing = backend.reg_get_string(hive, path, name, vendor_ref);
                    let (merged, prev_entry) = merge_composite_pair(
                        existing.as_ref().map(|s| s.value.as_str()),
                        entry_key,
                        default_entry_value,
                        pair_separator,
                        kv_separator,
                        *trailing_separator,
                    );
                    let orig_str = match (&existing, &prev_entry) {
                        (None, _) => VAL_ABSENT_SENTINEL.to_string(),
                        (Some(_), None) => SUBKEY_ABSENT_SENTINEL.to_string(),
                        (Some(_), Some(v)) => format!("entry:{}", v),
                    };
                    let new_str = if default_entry_value == ABSENT_SENTINEL {
                        SUBKEY_ABSENT_SENTINEL.to_string()
                    } else {
                        format!("entry:{}", default_entry_value)
                    };
                    let action_key = format_composite_action_key(
                        "Revert:",
                        CompositeKeyMeta {
                            hive,
                            path,
                            name,
                            entry_key,
                            pair_separator,
                            kv_separator,
                            trailing_separator: *trailing_separator,
                            vendor_ref,
                        },
                    );
                    let id = ledger.begin_change(&tweak.id, &action_key, &orig_str, &new_str)?;
                    recorded_ids.push(id);
                    if merged.is_empty() && default_entry_value == ABSENT_SENTINEL {
                        backend.reg_delete_value_for_vendor(hive, path, name, vendor_ref)?;
                    } else {
                        backend.reg_set_string(hive, path, name, &merged, false, vendor_ref)?;
                    }
                    ledger.commit_change(id)?;
                    reverted += 1;
                }
                TweakAction::RegistryDynamicDword {
                    hive,
                    path,
                    name,
                    default_value,
                    ..
                } => {
                    reverted += apply_registry_value(
                        RegChange { tweak_id: &tweak.id, prefix: "Revert:", hive, path, name, vendor: None },
                        RegDesired::Dword(*default_value),
                        true,
                        ledger,
                        backend,
                        &mut recorded_ids,
                    )?;
                }
                TweakAction::PowerCfgSetting {
                    subgroup_guid,
                    setting_guid,
                    scheme_guid,
                    default_ac,
                    default_dc,
                    scope,
                    ..
                } => {
                    let resolved_scheme = match scheme_guid {
                        Some(s) if !s.trim().is_empty() => {
                            crate::hardware::power::normalize_guid_str(s)
                        }
                        _ => backend.get_active_power_scheme()?,
                    };
                    // Exact per-side priors (never mirrored), as on the apply path.
                    let prior = match backend.read_power_setting_exact(
                        Some(&resolved_scheme),
                        subgroup_guid,
                        setting_guid,
                    ) {
                        Ok(pair) => pair,
                        Err(e) if is_unsupported_power_guid_error(&e) => {
                            tracing::warn!(
                                "Skipping unsupported power setting revert {}/{}: {}",
                                subgroup_guid,
                                setting_guid,
                                e
                            );
                            skipped_power += 1;
                            last_power_err = Some(e);
                            continue;
                        }
                        Err(e) => return Err(e),
                    };
                    let plan = crate::hardware::power::PowerSidePlan::new(
                        matches!(scope, PowerTargetScope::AcOnly | PowerTargetScope::AcAndDc)
                            .then_some(*default_ac),
                        matches!(scope, PowerTargetScope::DcOnly | PowerTargetScope::AcAndDc)
                            .then_some(*default_dc),
                        prior,
                    );
                    if plan.is_empty() {
                        let e = WinBlastError::Hardware(format!(
                            "Power setting {subgroup_guid}/{setting_guid}: the current value could not be read, so it was not reverted"
                        ));
                        tracing::warn!("{e}");
                        skipped_power += 1;
                        last_power_err = Some(e);
                        continue;
                    }
                    if plan.dropped {
                        tracing::warn!(
                            "Power setting {}/{}: one side could not be read and is left unchanged",
                            subgroup_guid,
                            setting_guid
                        );
                    }
                    let (ac_opt, dc_opt) = (plan.write_ac, plan.write_dc);
                    let action_key = format!(
                        "PowerCfgSetting:{}|{}|{}",
                        resolved_scheme,
                        crate::hardware::power::normalize_guid_str(subgroup_guid),
                        crate::hardware::power::normalize_guid_str(setting_guid)
                    );
                    let id = ledger.begin_change(
                        &tweak.id,
                        &format!("Revert:{}", action_key),
                        &plan.original_text(),
                        &plan.target_text(),
                    )?;
                    recorded_ids.push(id);
                    if let Err(e) = backend.write_power_setting_index(
                        Some(&resolved_scheme),
                        subgroup_guid,
                        setting_guid,
                        ac_opt,
                        dc_opt,
                        false,
                    ) {
                        if is_unsupported_power_guid_error(&e) {
                            tracing::warn!(
                                "Skipping unsupported power setting revert write {}/{}: {}",
                                subgroup_guid,
                                setting_guid,
                                e
                            );
                            // One side may have been written before the other was refused.
                            let _ = backend.write_power_setting_index(
                                Some(&resolved_scheme),
                                subgroup_guid,
                                setting_guid,
                                plan.prior_ac,
                                None,
                                false,
                            );
                            recorded_ids.pop();
                            ledger.discard_change(id)?;
                            skipped_power += 1;
                            last_power_err = Some(e);
                            continue;
                        }
                        return Err(e);
                    }
                    ledger.commit_change(id)?;
                    reverted += 1;
                }
                TweakAction::ServiceState {
                    service_name,
                    default_start_type,
                    ..
                } => {
                    let Some(current_start) = backend.get_service_start_type(service_name) else {
                        continue;
                    };
                    let prev_delayed = if current_start == 2 {
                        backend
                            .reg_get_dword(
                                "HKLM",
                                &format!(
                                    "SYSTEM\\CurrentControlSet\\Services\\{}",
                                    service_name.trim()
                                ),
                                "DelayedAutostart",
                            )
                            .unwrap_or(0)
                    } else {
                        0
                    };
                    let orig_str = if current_start == 2 && prev_delayed == 1 {
                        "2|delayed=1".to_string()
                    } else {
                        current_start.to_string()
                    };
                    let action_key = format!("ServiceState:{}", service_name);
                    let id = ledger.begin_change(
                        &tweak.id,
                        &format!("Revert:{}", action_key),
                        &orig_str,
                        &default_start_type.to_string(),
                    )?;
                    recorded_ids.push(id);
                    backend.set_service_start_type(service_name, *default_start_type)?;
                    ledger.commit_change(id)?;
                    reverted += 1;
                }
                TweakAction::ScheduledTask { task_path, enable } => {
                    let default_state = !*enable;
                    let prev = backend.get_task_enabled(task_path);
                    if prev.is_none() {
                        continue;
                    }
                    let current_str = prev
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| ABSENT_SENTINEL.to_string());
                    let action_key = format!("ScheduledTask:{}", task_path);
                    let id = ledger.begin_change(
                        &tweak.id,
                        &format!("Revert:{}", action_key),
                        &current_str,
                        &default_state.to_string(),
                    )?;
                    recorded_ids.push(id);
                    backend.set_scheduled_task_enabled(task_path, default_state)?;
                    ledger.commit_change(id)?;
                    reverted += 1;
                }
                TweakAction::AppXPackage { .. } => {}
                TweakAction::WindowsFeature {
                    feature_name,
                    kind,
                    enable,
                } => {
                    let feats = backend.list_optional_features()?;
                    let req_prefix = feature_name
                        .split_once("~~~~")
                        .map(|(p, _)| p)
                        .unwrap_or(feature_name);
                    let Some(feat) = feats.iter().find(|f| {
                        f.name.eq_ignore_ascii_case(feature_name)
                            || f.name
                                .split_once("~~~~")
                                .map(|(p, _)| p)
                                .unwrap_or(&f.name)
                                .eq_ignore_ascii_case(req_prefix)
                    }) else {
                        return Err(WinBlastError::TweakFailed(format!(
                            "Windows feature '{}' is not registered on this Windows edition (NotFound)",
                            feature_name
                        )));
                    };
                    let prev_enabled = matches!(
                        feat.state,
                        crate::core::risk::FeatureInstallState::Enabled
                            | crate::core::risk::FeatureInstallState::EnablePending
                    );
                    let revert_to = !*enable;
                    let action_key =
                        format!("WindowsFeature:{:?}|{}", kind, escape_pipe(feature_name));
                    let id = ledger.begin_change(
                        &tweak.id,
                        &format!("Revert:{}", action_key),
                        &prev_enabled.to_string(),
                        &revert_to.to_string(),
                    )?;
                    recorded_ids.push(id);
                    backend.set_optional_feature(feature_name, *kind, revert_to)?;
                    ledger.commit_change(id)?;
                    reverted += 1;
                }
            }
        }

        if reverted == 0 && skipped_power > 0 {
            if let Some(err) = last_power_err {
                return Err(err);
            }
        }

        Ok(reverted)
    })();

    if let Err(err) = res {
        rollback_recorded_ids(recorded_ids, ledger, backend);
        return Err(err);
    }

    for pid in consumed_prior_ids {
        ledger.rollback_entry(pid)?;
    }

    res
}

/// Roll back a single ledger entry using an explicit `SystemBackend`.
pub fn rollback_entry_with(
    entry: &LedgerEntry,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<()> {
    let _lock = mutation_guard();
    if !still_active(entry, ledger)? {
        return Ok(());
    }
    refuse_if_changed_later(entry, &ledger.get_history()?, &Default::default())?;
    rollback_entry_unchecked(entry, ledger, backend)
}

/// The caller's copy of a row can be stale (a second Undo click, two windows): the row is read
/// again under the mutation lock. `Ok(false)` when it was already rolled back, so the prior is
/// never restored twice; an error when the row is gone from the history.
fn still_active(entry: &LedgerEntry, ledger: &StateLedger) -> Result<bool> {
    if entry.rolled_back {
        return Ok(false);
    }
    match ledger.get_entry(entry.id)? {
        Some(row) => Ok(!row.rolled_back),
        None => Err(WinBlastError::Rollback(format!(
            "Change {} is no longer in the change history, so it was not undone",
            entry.id
        ))),
    }
}

/// [`rollback_entry_with`] without the check for newer changes; callers made it already, or (the
/// cooling modes) always restore what they recorded.
pub(crate) fn rollback_entry_unchecked(
    entry: &LedgerEntry,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> Result<()> {
    let _lock = mutation_guard();
    if !still_active(entry, ledger)? {
        return Ok(());
    }

    let raw_action = entry
        .action_type
        .strip_prefix("Revert:")
        .unwrap_or(&entry.action_type);
    let parts: Vec<&str> = raw_action.splitn(2, ':').collect();
    if parts.is_empty() {
        return Err(WinBlastError::invalid_input(
            "Empty action_type in ledger entry",
        ));
    }

    let kind = parts[0];
    let target = parts.get(1).copied().unwrap_or_default();
    if kind.starts_with("Registry")
        && target.get(..5).is_some_and(|t| t.eq_ignore_ascii_case("HKCU\\"))
        && backend.hkcu_is_session_user() == Some(false)
    {
        return Err(crate::core::error::SettingError::OtherUser.into());
    }
    // Plain original for the actions below; exact values around it follow at the end.
    let with_priors = entry;
    let plain;
    let entry = if entry.original_value.contains(PRIORS) {
        plain = LedgerEntry { original_value: plain_original(&entry.original_value).into(), ..entry.clone() };
        &plain
    } else {
        entry
    };

    match kind {
        "RegistryValue" => {
            let (hive, path, name) = parse_pipe_reg_target(target)?;
            let json = entry.original_value.strip_prefix(PRIOR_PREFIX).ok_or_else(|| {
                WinBlastError::invalid_input(format!(
                    "RegistryValue entry {} has no recorded prior state",
                    entry.id
                ))
            })?;
            let prior: RegValuePrior = serde_json::from_str(json)?;
            // Already as it was (a write Windows refused): nothing to restore, and trying would
            // fail again and leave an undo row for a change that never happened.
            if backend.reg_get_raw(&hive, &path, &name) != prior.raw {
                match &prior.raw {
                    Some(raw) => backend.reg_set_raw(&hive, &path, &name, raw)?,
                    None => backend.reg_delete_value_literal(&hive, &path, &name)?,
                }
            }
            if let Some(top) = &prior.created_key {
                delete_created_keys(backend, &hive, &path, top)?;
            }
        }
        "RegistryDword" => {
            let (raw_tgt, vendor_owned) = match target.rsplit_once("|vendor=") {
                Some((left, esc_v)) => (left, Some(unescape_pipe(esc_v))),
                None => (target, None),
            };
            let vendor_ref = vendor_owned.as_deref();
            let (hive, path, name) = if raw_tgt.contains('|') {
                parse_pipe_reg_target(raw_tgt)?
            } else {
                let first_slash = raw_tgt.find('\\').ok_or_else(|| {
                    WinBlastError::invalid_input(format!("Invalid registry target: {}", raw_tgt))
                })?;
                let last_slash = raw_tgt.rfind('\\').ok_or_else(|| {
                    WinBlastError::invalid_input(format!("Invalid registry target: {}", raw_tgt))
                })?;
                if first_slash == last_slash {
                    (
                        raw_tgt[..first_slash].to_string(),
                        String::new(),
                        raw_tgt[first_slash + 1..].to_string(),
                    )
                } else {
                    (
                        raw_tgt[..first_slash].to_string(),
                        raw_tgt[first_slash + 1..last_slash].to_string(),
                        raw_tgt[last_slash + 1..].to_string(),
                    )
                }
            };

            if entry.original_value == ABSENT_SENTINEL {
                backend.reg_delete_value_for_vendor(&hive, &path, &name, vendor_ref)?;
            } else {
                let original_val: u32 = entry.original_value.parse().map_err(|_| {
                    WinBlastError::invalid_input(format!(
                        "Invalid original value: {}",
                        entry.original_value
                    ))
                })?;
                backend.reg_set_dword_for_vendor(&hive, &path, &name, original_val, vendor_ref)?;
            }
        }
        "RegistryString" => {
            let (raw_tgt, vendor_owned) = match target.rsplit_once("|vendor=") {
                Some((left, esc_v)) => (left, Some(unescape_pipe(esc_v))),
                None => (target, None),
            };
            let vendor_ref = vendor_owned.as_deref();
            let (hive, path, name) = parse_pipe_reg_target(raw_tgt)?;
            if entry.original_value == ABSENT_SENTINEL {
                backend.reg_delete_value_for_vendor(&hive, &path, &name, vendor_ref)?;
            } else if let Some(s) = entry.original_value.strip_prefix("expand_sz:") {
                backend.reg_set_string(&hive, &path, &name, s, true, vendor_ref)?;
            } else if let Some(s) = entry.original_value.strip_prefix("sz:") {
                backend.reg_set_string(&hive, &path, &name, s, false, vendor_ref)?;
            } else {
                backend.reg_set_string(
                    &hive,
                    &path,
                    &name,
                    &entry.original_value,
                    false,
                    vendor_ref,
                )?;
            }
        }
        "RegistryDelete" => {
            let (hive, path, name) = parse_pipe_reg_target(target)?;
            if entry.action_type.starts_with("Revert:") && entry.original_value == ABSENT_SENTINEL {
                backend.reg_delete_value(&hive, &path, &name)?;
            } else if entry.original_value != ABSENT_SENTINEL {
                let snap: RegRawSnapshot = serde_json::from_str(&entry.original_value)?;
                backend.reg_set_raw(&hive, &path, &name, &snap)?;
            }
        }
        "RegistryDeleteTree" => {
            let (hive, esc_path) = target.split_once('\\').ok_or_else(|| {
                WinBlastError::invalid_input(format!("Invalid tree target: {}", target))
            })?;
            let path = unescape_pipe(esc_path);
            if entry.action_type.starts_with("Revert:") && entry.original_value == ABSENT_SENTINEL {
                backend.reg_delete_tree(hive, &path)?;
            } else if entry.original_value != ABSENT_SENTINEL {
                let tree: RegTreeSnapshot = serde_json::from_str(&entry.original_value)?;
                backend.reg_restore_tree(hive, &path, &tree)?;
            }
        }
        "RegistryBinaryBit" => {
            let segs: Vec<&str> = target.split('|').collect();
            if segs.len() == 3 {
                let base = format!("{}|{}", segs[0], segs[1]);
                let (hive, path, name) = parse_pipe_reg_target(&base)?;
                let byte_index: usize = segs[2].parse().map_err(|_| {
                    WinBlastError::invalid_input(format!(
                        "Invalid byte_index in RegistryBinaryBit target: {}",
                        target
                    ))
                })?;
                if entry.original_value == ABSENT_SENTINEL {
                    backend.reg_delete_value(&hive, &path, &name)?;
                } else if let Some((mask_s, bits_s)) = entry.original_value.split_once('|') {
                    let bit_mask: u8 = mask_s.parse().map_err(|_| {
                        WinBlastError::TweakFailed(format!(
                            "Invalid bit_mask in RegistryBinaryBit: {}",
                            entry.original_value
                        ))
                    })?;
                    let orig_bits: u8 = bits_s.parse().map_err(|_| {
                        WinBlastError::TweakFailed(format!(
                            "Invalid orig_bits in RegistryBinaryBit: {}",
                            entry.original_value
                        ))
                    })?;
                    let Some(mut live_bytes) = backend.reg_get_binary(&hive, &path, &name) else {
                        // Tolerate out-of-order Backup Center rollback when another entry already deleted the value
                        tracing::warn!(
                            "Binary value {}\\{}\\{} already absent during bit rollback; skipping bit restore",
                            hive,
                            path,
                            name
                        );
                        ledger.rollback_entry(entry.id)?;
                        return Ok(());
                    };
                    if live_bytes.len() <= byte_index {
                        return Err(WinBlastError::TweakFailed(format!(
                            "Binary value {}\\{}\\{} shorter than byte_index {} (len={})",
                            hive,
                            path,
                            name,
                            byte_index,
                            live_bytes.len()
                        )));
                    }
                    live_bytes[byte_index] =
                        (live_bytes[byte_index] & !bit_mask) | (orig_bits & bit_mask);
                    backend.reg_set_binary(&hive, &path, &name, &live_bytes)?;
                } else if let Some(hex) = entry.original_value.strip_prefix("hex:") {
                    let orig_bytes = decode_hex(hex)?;
                    backend.reg_set_binary(&hive, &path, &name, &orig_bytes)?;
                } else {
                    return Err(WinBlastError::TweakFailed(format!(
                        "Malformed binary rollback payload: {}",
                        entry.original_value
                    )));
                }
            } else {
                let (hive, path, name) = parse_pipe_reg_target(target)?;
                if entry.original_value == ABSENT_SENTINEL {
                    backend.reg_delete_value(&hive, &path, &name)?;
                } else if let Some(hex) = entry.original_value.strip_prefix("hex:") {
                    let orig_bytes = decode_hex(hex)?;
                    backend.reg_set_binary(&hive, &path, &name, &orig_bytes)?;
                } else {
                    return Err(WinBlastError::TweakFailed(format!(
                        "Malformed binary rollback payload: {}",
                        entry.original_value
                    )));
                }
            }
        }
        "CompositeStringKey" => {
            // Format: {hive}\{esc_path}|{esc_name}#{esc_entry_key}|sep={...}|kv={...}|trail={0|1}[|vendor={...}]
            let parts_meta: Vec<&str> = target.split('|').collect();
            if parts_meta.len() < 5 {
                return Err(WinBlastError::TweakFailed(format!(
                    "Malformed CompositeStringKey target: {}",
                    target
                )));
            }
            let pipe_left = format!("{}|{}", parts_meta[0], parts_meta[1]);
            let (base_pipe, esc_entry) = pipe_left.split_once('#').ok_or_else(|| {
                WinBlastError::TweakFailed(format!("Missing composite entry key in {}", target))
            })?;
            let (hive, path, name) = parse_pipe_reg_target(base_pipe)?;
            let entry_key = unescape_pipe(esc_entry);
            let pair_sep = parts_meta[2]
                .strip_prefix("sep=")
                .map(unescape_pipe)
                .unwrap_or_else(|| ";".to_string());
            let kv_sep = parts_meta[3]
                .strip_prefix("kv=")
                .map(unescape_pipe)
                .unwrap_or_else(|| "=".to_string());
            let trail = parts_meta[4].strip_prefix("trail=") == Some("1");
            let vendor_owned = parts_meta[5..]
                .iter()
                .find_map(|p| p.strip_prefix("vendor=").map(unescape_pipe));
            let vendor_ref = vendor_owned.as_deref();

            let live = backend.reg_get_string(&hive, &path, &name, vendor_ref);
            let restore_val = if entry.original_value == VAL_ABSENT_SENTINEL
                || entry.original_value == SUBKEY_ABSENT_SENTINEL
            {
                ABSENT_SENTINEL
            } else if let Some(v) = entry.original_value.strip_prefix("entry:") {
                v
            } else {
                &entry.original_value
            };
            let (merged, _) = merge_composite_pair(
                live.as_ref().map(|s| s.value.as_str()),
                &entry_key,
                restore_val,
                &pair_sep,
                &kv_sep,
                trail,
            );
            if merged.is_empty() && entry.original_value == VAL_ABSENT_SENTINEL {
                backend.reg_delete_value_for_vendor(&hive, &path, &name, vendor_ref)?;
            } else {
                backend.reg_set_string(&hive, &path, &name, &merged, false, vendor_ref)?;
            }
        }
        "RegistryDynamicDword" => {
            let (hive, path, name) = parse_pipe_reg_target(target)?;
            if entry.original_value == ABSENT_SENTINEL {
                backend.reg_delete_value(&hive, &path, &name)?;
            } else {
                let original_val: u32 = entry.original_value.parse().map_err(|_| {
                    WinBlastError::TweakFailed(format!(
                        "Invalid original value: {}",
                        entry.original_value
                    ))
                })?;
                backend.reg_set_dword(&hive, &path, &name, original_val)?;
            }
        }
        "PowerCfgSetting" => {
            let mut segs = target.splitn(3, '|');
            let scheme = segs.next().unwrap_or_default();
            let subgroup = segs.next().unwrap_or_default();
            let setting = segs.next().unwrap_or_default();
            if scheme.is_empty() || subgroup.is_empty() || setting.is_empty() {
                return Err(WinBlastError::TweakFailed(format!(
                    "Invalid PowerCfg target: {}",
                    target
                )));
            }
            let (ac, dc) = parse_power_indices(&entry.original_value);
            if ac.is_none() && dc.is_none() {
                return Err(WinBlastError::Rollback(format!(
                    "Malformed PowerCfgSetting original_value '{}'",
                    entry.original_value
                )));
            }
            backend.write_power_setting_index(Some(scheme), subgroup, setting, ac, dc, false)?;
        }
        "WindowsFeature" => {
            let (feat_name, feat_kind) = if let Some((kind_s, esc_name)) = target.split_once('|') {
                (unescape_pipe(esc_name), parse_feature_kind(kind_s))
            } else if let Some((name_s, kind_s)) = target.rsplit_once(':') {
                (name_s.to_string(), parse_feature_kind(kind_s))
            } else {
                return Err(WinBlastError::Rollback(format!(
                    "Malformed WindowsFeature rollback target '{}'",
                    target
                )));
            };
            let orig_en = if let Ok(b) = entry.original_value.parse::<bool>() {
                b
            } else if entry.original_value.eq_ignore_ascii_case("Enabled")
                || entry.original_value.eq_ignore_ascii_case("EnablePending")
            {
                true
            } else if entry.original_value.eq_ignore_ascii_case("Disabled")
                || entry.original_value.eq_ignore_ascii_case("DisablePending")
            {
                false
            } else {
                return Err(WinBlastError::Rollback(format!(
                    "Malformed WindowsFeature original_value '{}'",
                    entry.original_value
                )));
            };
            backend.set_optional_feature(&feat_name, feat_kind, orig_en)?;
        }
        "ServiceState" => {
            let service_name = target;
            if entry.original_value != ABSENT_SENTINEL {
                let (start_str, was_delayed) =
                    if let Some((s, d)) = entry.original_value.split_once("|delayed=") {
                        (s.trim(), d.trim() == "1")
                    } else {
                        (entry.original_value.trim(), false)
                    };
                let original_start: u32 = start_str.parse().map_err(|_| {
                    WinBlastError::TweakFailed(format!(
                        "Invalid original service start: {}",
                        entry.original_value
                    ))
                })?;
                if was_delayed && original_start == 2 {
                    let svc_path = format!(
                        "SYSTEM\\CurrentControlSet\\Services\\{}",
                        service_name.trim()
                    );
                    if let Err(e) = backend.reg_set_dword("HKLM", &svc_path, "DelayedAutostart", 1)
                    {
                        tracing::warn!(
                            "Failed to restore DelayedAutostart for {}: {}",
                            service_name,
                            e
                        );
                    }
                }
                // A service that was uninstalled meanwhile has nothing to restore. Only a
                // confirmed "not installed" is passed over; an unreadable one keeps the error.
                if let Err(e) = backend.set_service_start_type(service_name, original_start) {
                    if !matches!(
                        backend.probe_service_start(service_name),
                        crate::scanner::service_scanner::ServiceStart::NotInstalled
                    ) {
                        return Err(e);
                    }
                }
            }
        }
        "ScheduledTask" => {
            let task_path = target;
            if entry.original_value != ABSENT_SENTINEL {
                let original_enabled = if let Ok(b) = entry.original_value.parse::<bool>() {
                    b
                } else if entry.original_value.eq_ignore_ascii_case("enabled") {
                    true
                } else if entry.original_value.eq_ignore_ascii_case("disabled") {
                    false
                } else {
                    return Err(WinBlastError::Rollback(format!(
                        "Malformed ScheduledTask original_value '{}'",
                        entry.original_value
                    )));
                };
                // Removed or renamed meanwhile (an update did it): nothing to restore. A failed
                // single read is not proof of that, so absence is confirmed in a full listing.
                if let Err(e) = backend.set_scheduled_task_enabled(task_path, original_enabled) {
                    let gone = backend.get_task_enabled(task_path).is_none()
                        && backend.load_task_cache().lookup(task_path) == Some(None);
                    if !gone {
                        return Err(e);
                    }
                }
            }
        }
        // A WinBlast task that was removed: registered again from its recorded XML.
        "MaintenanceTask" => {
            if entry.original_value != ABSENT_SENTINEL {
                backend.restore_task_xml(target, &entry.original_value).map_err(WinBlastError::Rollback)?;
            }
        }
        "CleanTargets" | "DiskCleanup" | "AppXBatch" | "AppXPackage" | "App" => {
            return Err(WinBlastError::Rollback(format!(
                "{} '{}' is non-reversible",
                kind, target
            )));
        }
        "StartupApproved" => {
            let entry_id = unescape_pipe(target);
            if entry_id.is_empty() {
                return Err(WinBlastError::Rollback(
                    "Missing startup entry ID".to_string(),
                ));
            }
            let orig_en = if let Ok(b) = entry.original_value.parse::<bool>() {
                b
            } else if entry.original_value.eq_ignore_ascii_case("enabled") {
                true
            } else if entry.original_value.eq_ignore_ascii_case("disabled") {
                false
            } else {
                return Err(WinBlastError::Rollback(format!(
                    "Malformed StartupApproved original_value '{}'",
                    entry.original_value
                )));
            };
            backend.set_startup_entry_enabled_by_id(&entry_id, orig_en)?;
        }
        "Startup" => {
            return Err(WinBlastError::Rollback(format!(
                "Legacy startup entry '{}' cannot be rolled back without an entry ID",
                target
            )));
        }
        "PowerCfg" => match target {
            "ActiveScheme" | "UltimateScheme" => {
                let prev_guid = entry.original_value.trim();
                if prev_guid.is_empty() {
                    return Err(WinBlastError::Rollback(
                        "Missing previous power scheme GUID".to_string(),
                    ));
                }
                backend.set_active_power_scheme(prev_guid)?;
            }
            "Hibernation" => {
                let orig_en = parse_prior_flag("PowerCfg:Hibernation", &entry.original_value, ENABLED_WORDS)?;
                backend.set_hibernation_enabled(orig_en)?;
            }
            "UsbPowerSaving" => {
                let orig_en =
                    parse_prior_flag("PowerCfg:UsbPowerSaving", &entry.original_value, ENABLED_WORDS)?;
                backend.set_usb_power_saving_enabled(orig_en)?;
            }
            _ => {
                return Err(WinBlastError::Rollback(format!(
                    "Unsupported PowerCfg rollback target '{}'",
                    target
                )));
            }
        },
        "DnsConfig" => {
            crate::executor::dns_engine::restore(target, &entry.original_value, backend)?;
        }
        "SystemProtection" => {
            backend.set_system_protection(parse_prior_flag(
                "SystemProtection",
                &entry.original_value,
                ON_OFF_WORDS,
            )?)?;
        }
        "ThermalLever" => {
            crate::modes::thermal_modes::restore_from_ledger(backend, &entry.original_value)?;
        }
        "HostsBlock" | "GpuHags" | "GpuMpo" | "GpuMsi" | "CoreParking" => match kind {
            "HostsBlock" => match entry.new_value.strip_prefix("hosts:") {
                Some(list) => {
                    let hosts: Vec<String> = list
                        .split(',')
                        .map(str::trim)
                        .filter(|h| !h.is_empty())
                        .map(String::from)
                        .collect();
                    match backend.read_hosts_file() {
                        Some(existing) => {
                            let (updated, changed) =
                                crate::executor::ps_runner::unblock_hosts_in_content(&existing, &hosts);
                            if changed {
                                backend.write_hosts_file(&updated)?;
                            }
                        }
                        None if backend.hosts_file_exists() => {
                            return Err(WinBlastError::Rollback("The hosts file cannot be read".into()));
                        }
                        None => {}
                    }
                }
                None => {
                    if backend.read_hosts_file().is_none() && backend.hosts_file_exists() {
                        return Err(WinBlastError::Rollback("The hosts file cannot be read".into()));
                    }
                    crate::executor::ps_runner::unblock_telemetry_hosts_with(backend)?;
                }
            },
            "GpuHags" => {
                let orig_hags = parse_prior_flag("GpuHags", &entry.original_value, TRUE_FALSE_WORDS)?;
                backend.set_hags(orig_hags).map_err(WinBlastError::Io)?;
            }
            "GpuMpo" => {
                let orig_mpo = parse_prior_flag("GpuMpo", &entry.original_value, TRUE_FALSE_WORDS)?;
                backend
                    .set_mpo_disabled(orig_mpo)
                    .map_err(WinBlastError::Io)?;
            }
            "GpuMsi" => {
                if target.is_empty() {
                    return Err(WinBlastError::Rollback(
                        "Missing GPU PnP device ID".to_string(),
                    ));
                }
                // Recorded as "<msi bool>|<priority>"; anything else is refused rather than
                // restored with a guessed priority.
                let malformed = || {
                    WinBlastError::Rollback(format!(
                        "Malformed GpuMsi original_value '{}'",
                        entry.original_value
                    ))
                };
                let (msi_s, prio_s) = entry.original_value.split_once('|').ok_or_else(malformed)?;
                let msi = parse_prior_flag("GpuMsi", msi_s, TRUE_FALSE_WORDS)?;
                let prio: u32 = prio_s.parse().map_err(|_| malformed())?;
                backend
                    .set_gpu_msi_mode(target, msi, prio)
                    .map_err(WinBlastError::Io)?;
            }
            "CoreParking" => {
                if let Some(snap) =
                    crate::hardware::parking::ParkingSnapshot::deserialize(&entry.original_value)
                {
                    backend.apply_parking_snapshot(&snap)?;
                } else if entry.original_value == "unparked" {
                    backend.unpark_all_cores()?;
                } else {
                    backend.restore_stock_parking()?;
                }
            }
            _ => {}
        },
        _ => {
            return Err(WinBlastError::TweakFailed(format!(
                "Unknown action type in ledger: {}",
                kind
            )));
        }
    }

    restore_exact_priors(&with_priors.original_value, backend)?;
    ledger.rollback_entry(entry.id)?;
    Ok(())
}

// ── Public Backward-Compatible Wrappers (Delegate to `RealBackend`) ──────────

pub fn rollback_entry(entry: &LedgerEntry, ledger: &StateLedger) -> Result<()> {
    rollback_entry_with(entry, ledger, &RealBackend)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::SandboxEnv;
    use crate::core::risk::{OsRequirement, Reversibility, RiskLevel, RiskValuation};

    #[test]
    fn test_rollback_revert_prefix_in_sandbox() {
        let sbx = SandboxEnv::new();
        let ledger = StateLedger::in_memory().expect("Failed to create memory ledger");

        let _entry_id = ledger
            .record_change(
                "test_tweak",
                "Revert:RegistryDword:HKCU\\Software\\WinBlast0_Test\\TestVal",
                "1",
                "0",
            )
            .expect("Failed to record change");

        let history = ledger.get_history().expect("Failed to get history");
        assert_eq!(history.len(), 1);

        rollback_entry_with(&history[0], &ledger, &sbx).expect("Failed to roll back revert entry");

        let updated = ledger.get_history().expect("Failed to get updated history");
        assert!(updated[0].rolled_back);
        assert_eq!(
            sbx.reg_get_dword("HKCU", "Software\\WinBlast0_Test", "TestVal"),
            Some(1)
        );
    }

    #[test]
    fn test_absent_key_rolls_back_by_deleting() {
        let sbx = SandboxEnv::new();
        let ledger = StateLedger::in_memory().expect("Failed to create memory ledger");
        let tweak = TweakDefinition {
            id: "test_absent".into(),
            title: "Test".into(),
            category: "OS Settings".into(),
            description: "Desc".into(),
            easy_mode_included: true,
            os_req: crate::core::risk::OsRequirement {
                min_build: 19041,
                max_build: None,
                editions: vec![],
            },
            valuation: crate::core::risk::RiskValuation {
                stability_risk: crate::core::risk::RiskLevel::Safe,
                performance_gain: 1,
                privacy_gain: 0,
                reversibility: crate::core::risk::Reversibility::Instant,
                broken_features: vec![],
                security: Default::default(),
            },
            actions: vec![TweakAction::RegistryDword {
                hive: "HKCU".into(),
                path: "Software\\WinBlast0_Test".into(),
                name: "TransientKey".into(),
                optimized_value: 1,
                default_value: 0,
                only_if_key_exists: false,
                absent_is_default: false,
            }],
            gpu_vendor: None,
            sub_category: None,
            unattend_safe: false,
            source_attribution: None,
            fallbacks: Vec::new(),
            prerequisites: Vec::new(),
            conflicts_with: Vec::new(),
        };

        assert_eq!(
            sbx.reg_get_dword("HKCU", "Software\\WinBlast0_Test", "TransientKey"),
            None
        );
        apply_tweak_with(&tweak, &ledger, &sbx).unwrap();
        assert_eq!(
            sbx.reg_get_dword("HKCU", "Software\\WinBlast0_Test", "TransientKey"),
            Some(1)
        );

        let hist = ledger.get_history().unwrap();
        rollback_entry_with(&hist[0], &ledger, &sbx).unwrap();
        assert_eq!(
            sbx.reg_get_dword("HKCU", "Software\\WinBlast0_Test", "TransientKey"),
            None
        );
    }

    #[test]
    fn test_batch1_engine_edge_cases_and_atomic_revert() {
        use crate::core::risk::{
            OptionalFeatureKind, OsRequirement, Reversibility, RiskLevel, RiskValuation,
        };

        let mk_tweak = |id: &str,
                        min_build: u32,
                        gpu_vendor: Option<&str>,
                        actions: Vec<TweakAction>| TweakDefinition {
            id: id.into(),
            title: id.into(),
            category: "OS Settings".into(),
            description: String::new(),
            easy_mode_included: false,
            os_req: OsRequirement {
                min_build,
                max_build: None,
                editions: vec![],
            },
            valuation: RiskValuation {
                stability_risk: RiskLevel::Safe,
                performance_gain: 1,
                privacy_gain: 0,
                reversibility: Reversibility::Instant,
                broken_features: vec![],
                security: Default::default(),
            },
            actions,
            gpu_vendor: gpu_vendor.map(str::to_string),
            sub_category: None,
            unattend_safe: false,
            source_attribution: None,
            fallbacks: Vec::new(),
            prerequisites: Vec::new(),
            conflicts_with: Vec::new(),
        };

        // 1. OS + GPU vendor guard on apply/revert
        let sbx = SandboxEnv::new();
        {
            let mut st = sbx.inner.write().unwrap();
            st.os_info.build_number = 19041;
            st.gpus
                .retain(|g| g.vendor == crate::hardware::gpu::GpuVendor::Nvidia);
        }
        let ledger = StateLedger::in_memory().unwrap();
        let win11_tweak = mk_tweak(
            "win11_only",
            22621,
            None,
            vec![TweakAction::RegistryDword {
                hive: "HKCU".into(),
                path: "Software\\WinBlast0_Test".into(),
                name: "Val".into(),
                optimized_value: 1,
                default_value: 0,
                only_if_key_exists: false,
                absent_is_default: false,
            }],
        );
        assert!(matches!(
            apply_tweak_with(&win11_tweak, &ledger, &sbx),
            Err(WinBlastError::OsIncompatible(_))
        ));
        let amd_tweak = mk_tweak(
            "amd_only",
            19041,
            Some("AMD"),
            vec![TweakAction::RegistryDword {
                hive: "HKLM".into(),
                path: "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\0000".into(),
                name: "EnableUlps".into(),
                optimized_value: 0,
                default_value: 1,
                only_if_key_exists: false,
                absent_is_default: false,
            }],
        );
        assert!(matches!(
            revert_tweak_with(&amd_tweak, &ledger, &sbx),
            Err(WinBlastError::Hardware(_))
        ));

        // 2. Atomic reverse rollback on mid-revert_tweak_with failure
        let rev_fail_tweak = mk_tweak(
            "rev_atomic",
            19041,
            None,
            vec![
                TweakAction::RegistryDword {
                    hive: "HKCU".into(),
                    path: "Software\\WinBlast0_Test".into(),
                    name: "Step0".into(),
                    optimized_value: 1,
                    default_value: 0,
                    only_if_key_exists: false,
                    absent_is_default: false,
                },
                TweakAction::WindowsFeature {
                    feature_name: "NonExistentFeature".into(),
                    kind: OptionalFeatureKind::OptionalFeature,
                    enable: false,
                },
            ],
        );
        sbx.reg_set_dword("HKCU", "Software\\WinBlast0_Test", "Step0", 1)
            .unwrap();
        assert!(revert_tweak_with(&rev_fail_tweak, &ledger, &sbx).is_err());
        assert_eq!(
            sbx.reg_get_dword("HKCU", "Software\\WinBlast0_Test", "Step0"),
            Some(1)
        );
        assert!(ledger.get_history().unwrap().iter().all(|e| e.rolled_back));

        // 3. RegistryDelete revert marks consumed prior snapshot rolled_back = 1
        let del_tweak = mk_tweak(
            "del_consumed",
            19041,
            None,
            vec![TweakAction::RegistryDelete {
                hive: "HKCU".into(),
                path: "Software\\WinBlast0_Test".into(),
                name: "DelMe".into(),
            }],
        );
        sbx.reg_set_raw(
            "HKCU",
            "Software\\WinBlast0_Test",
            "DelMe",
            &RegRawSnapshot {
                reg_type: 4,
                hex_bytes: "05000000".into(),
            },
        )
        .unwrap();
        apply_tweak_with(&del_tweak, &ledger, &sbx).unwrap();
        revert_tweak_with(&del_tweak, &ledger, &sbx).unwrap();
        let del_prior = ledger
            .get_history()
            .unwrap()
            .into_iter()
            .find(|e| e.tweak_id == "del_consumed" && !e.action_type.starts_with("Revert:"))
            .unwrap();
        assert!(del_prior.rolled_back);

        // 4. RegistryBinaryBit: revert seeds from default_full_hex when absent, and out-of-order rollback tolerates __ABSENT__
        let bin_tweak = mk_tweak(
            "bin_seed_rev",
            19041,
            None,
            vec![
                TweakAction::RegistryBinaryBit {
                    hive: "HKCU".into(),
                    path: "Software\\WinBlast0_Test".into(),
                    name: "MaskVal".into(),
                    byte_index: 0,
                    min_length: 4,
                    bit_mask: 0x02,
                    optimized_bits: 0x00,
                    default_bits: 0x02,
                    create_if_missing: true,
                    default_full_hex: Some("9e3e0780".into()),
                },
                TweakAction::RegistryBinaryBit {
                    hive: "HKCU".into(),
                    path: "Software\\WinBlast0_Test".into(),
                    name: "MaskVal".into(),
                    byte_index: 0,
                    min_length: 4,
                    bit_mask: 0x04,
                    optimized_bits: 0x00,
                    default_bits: 0x04,
                    create_if_missing: true,
                    default_full_hex: Some("9e3e0780".into()),
                },
            ],
        );
        revert_tweak_with(&bin_tweak, &ledger, &sbx).unwrap();
        assert_eq!(
            sbx.reg_get_binary("HKCU", "Software\\WinBlast0_Test", "MaskVal")
                .unwrap()[0],
            0x9e
        );
        // Now delete MaskVal via rolling back first entry (__ABSENT__), then roll back second entry out-of-order
        let bin_entries: Vec<_> = ledger
            .get_history()
            .unwrap()
            .into_iter()
            .filter(|e| e.tweak_id == "bin_seed_rev" && !e.rolled_back)
            .collect();
        // Reverse order (oldest first -> original_value == __ABSENT__ deletes MaskVal)
        rollback_entry_with(&bin_entries[1], &ledger, &sbx).unwrap();
        assert!(sbx
            .reg_get_binary("HKCU", "Software\\WinBlast0_Test", "MaskVal")
            .is_none());
        rollback_entry_with(&bin_entries[0], &ledger, &sbx).unwrap();

        // 5. CompositeStringKey with `#` in path/name/entry_key + existing empty "" preservation + pipe RegistryDword
        sbx.reg_set_string(
            "HKCU",
            "Software\\Test#Hash",
            "Val#Pipe|Name",
            "",
            false,
            None,
        )
        .unwrap();
        let comp_tweak = mk_tweak(
            "comp_hash_empty",
            19041,
            None,
            vec![
                TweakAction::CompositeStringKey {
                    hive: "HKCU".into(),
                    path: "Software\\Test#Hash".into(),
                    name: "Val#Pipe|Name".into(),
                    entry_key: "Key#1".into(),
                    optimized_entry_value: "1".into(),
                    default_entry_value: "0".into(),
                    pair_separator: ";".into(),
                    kv_separator: "=".into(),
                    trailing_separator: true,
                },
                TweakAction::RegistryDword {
                    hive: "HKCU".into(),
                    path: "Software\\Test#Hash".into(),
                    name: "Pipe|Dword#Name".into(),
                    optimized_value: 7,
                    default_value: 3,
                    only_if_key_exists: false,
                    absent_is_default: false,
                },
            ],
        );
        sbx.reg_set_dword("HKCU", "Software\\Test#Hash", "Pipe|Dword#Name", 3)
            .unwrap();
        apply_tweak_with(&comp_tweak, &ledger, &sbx).unwrap();
        for e in ledger
            .get_history()
            .unwrap()
            .into_iter()
            .filter(|e| e.tweak_id == "comp_hash_empty" && !e.rolled_back)
        {
            rollback_entry_with(&e, &ledger, &sbx).unwrap();
        }
        assert_eq!(
            sbx.reg_get_string("HKCU", "Software\\Test#Hash", "Val#Pipe|Name", None)
                .map(|s| s.value),
            Some(String::new())
        );
        assert_eq!(
            sbx.reg_get_dword("HKCU", "Software\\Test#Hash", "Pipe|Dword#Name"),
            Some(3)
        );

        // 6. Malformed PowerCfgSetting original_value must error and stay un-rolled-back
        let bad_pwr_id = ledger
            .record_change(
                "bad_pwr",
                "PowerCfgSetting:381b4222-f694-41f0-9685-ff5bb260df2e|54533251-82be-4824-96c1-47b60b740d00|0cc5b647-c1df-4637-891a-dec35c318583",
                "corrupted",
                "ac=100",
            )
            .unwrap();
        let bad_pwr_entry = ledger
            .get_history()
            .unwrap()
            .into_iter()
            .find(|e| e.id == bad_pwr_id)
            .unwrap();
        assert!(rollback_entry_with(&bad_pwr_entry, &ledger, &sbx).is_err());
        assert!(
            !ledger
                .get_history()
                .unwrap()
                .into_iter()
                .find(|e| e.id == bad_pwr_id)
                .unwrap()
                .rolled_back
        );

        // 7. DelayedAutostart snapshot & restore via ServiceState
        {
            let mut st = sbx.inner.write().unwrap();
            st.services.insert("mapsbroker".into(), 2);
            st.registry.insert(
                (
                    "HKLM".into(),
                    "system\\currentcontrolset\\services\\mapsbroker".into(),
                    "delayedautostart".into(),
                ),
                1,
            );
        }
        let svc_tweak = mk_tweak(
            "svc_delayed",
            19041,
            None,
            vec![TweakAction::ServiceState {
                service_name: "MapsBroker".into(),
                target_start_type: 4,
                default_start_type: 2,
            }],
        );
        apply_tweak_with(&svc_tweak, &ledger, &sbx).unwrap();
        let svc_entry = ledger
            .get_history()
            .unwrap()
            .into_iter()
            .find(|e| e.tweak_id == "svc_delayed")
            .unwrap();
        assert_eq!(svc_entry.original_value, "2|delayed=1");
        sbx.reg_delete_value(
            "HKLM",
            "SYSTEM\\CurrentControlSet\\Services\\MapsBroker",
            "DelayedAutostart",
        )
        .unwrap();
        rollback_entry_with(&svc_entry, &ledger, &sbx).unwrap();
        assert_eq!(sbx.get_service_start_type("MapsBroker"), Some(2));
        assert_eq!(
            sbx.reg_get_dword(
                "HKLM",
                "SYSTEM\\CurrentControlSet\\Services\\MapsBroker",
                "DelayedAutostart"
            ),
            Some(1)
        );
    }

    #[test]
    fn test_core_parking_snapshot_and_legacy_rollback() {
        let sbx = SandboxEnv::new();
        let ledger = StateLedger::in_memory().expect("Failed to create memory ledger");

        // 1. Exact ParkingSnapshot JSON rollback
        let orig_snap = crate::hardware::parking::ParkingSnapshot {
            scheme: None,
            min_ac: 0,
            min_dc: 100,
            max_ac: 75,
            max_dc: 50,
            min1: Some((25, 10)),
            max1: Some((100, 100)),
        };
        sbx.unpark_all_cores().unwrap();
        assert!(sbx.detect_core_parking().is_fully_unparked);

        let snap_id = ledger
            .record_change(
                "cpu_unpark_all",
                "CoreParking:AllLogicalCores",
                &orig_snap.serialize(),
                "unparked",
            )
            .unwrap();
        let snap_entry = ledger
            .get_history()
            .unwrap()
            .into_iter()
            .find(|e| e.id == snap_id)
            .unwrap();
        rollback_entry_with(&snap_entry, &ledger, &sbx).unwrap();

        let cp_after = sbx.detect_core_parking();
        assert_eq!(cp_after.min_cores_ac_pct, 0);
        assert_eq!(cp_after.min_cores_dc_pct, 100);
        assert_eq!(cp_after.max_cores_ac_pct, 75);
        assert_eq!(cp_after.max_cores_dc_pct, 50);
        assert_eq!(cp_after.pcore_min_ac_pct, Some(25));
        assert_eq!(cp_after.pcore_min_dc_pct, Some(10));
        assert!(!cp_after.is_fully_unparked);

        // 2. Legacy string fallback ("unparked" / "parked")
        let legacy_unpark_id = ledger
            .record_change(
                "cpu_parking_stock",
                "CoreParking:AllLogicalCores",
                "unparked",
                "parked",
            )
            .unwrap();
        let legacy_unpark_entry = ledger
            .get_history()
            .unwrap()
            .into_iter()
            .find(|e| e.id == legacy_unpark_id)
            .unwrap();
        rollback_entry_with(&legacy_unpark_entry, &ledger, &sbx).unwrap();
        assert!(sbx.detect_core_parking().is_fully_unparked);

        let legacy_park_id = ledger
            .record_change(
                "cpu_unpark_all",
                "CoreParking:AllLogicalCores",
                "parked",
                "unparked",
            )
            .unwrap();
        let legacy_park_entry = ledger
            .get_history()
            .unwrap()
            .into_iter()
            .find(|e| e.id == legacy_park_id)
            .unwrap();
        rollback_entry_with(&legacy_park_entry, &ledger, &sbx).unwrap();
        let cp_stock = sbx.detect_core_parking();
        assert!(!cp_stock.is_fully_unparked);
        assert_eq!(cp_stock.min_cores_ac_pct, 10);
        assert_eq!(cp_stock.min_cores_dc_pct, 5);
    }

    #[test]
    fn test_apply_tweak_fallback_execution() {
        let sbx = SandboxEnv::new();
        let ledger = StateLedger::in_memory().expect("Failed to create memory ledger");

        // Primary action attempts to update a non-existent binary key with create_if_missing: false (fails)
        let primary_failing_action = TweakAction::RegistryBinaryBit {
            hive: "HKLM".to_string(),
            path: r"SOFTWARE\WinBlastTest\NonExistent".to_string(),
            name: "NonExistentBinary".to_string(),
            byte_index: 0,
            min_length: 4,
            bit_mask: 0x01,
            optimized_bits: 0x01,
            default_bits: 0x00,
            create_if_missing: false,
            default_full_hex: None,
        };

        // Fallback strategy attempts standard DWORD registry write (succeeds)
        let fallback_working_action = TweakAction::RegistryDword {
            hive: "HKLM".to_string(),
            path: r"SOFTWARE\WinBlastTest\FallbackWorking".to_string(),
            name: "FallbackApplied".to_string(),
            optimized_value: 42,
            default_value: 0,
            only_if_key_exists: false,
            absent_is_default: false,
        };

        let tweak = TweakDefinition {
            id: "test_fallback_tweak".to_string(),
            title: "Test Fallback Tweak".to_string(),
            category: "Testing".to_string(),
            sub_category: None,
            description: "Verifies fallback execution when primary strategy fails".to_string(),
            easy_mode_included: false,
            os_req: OsRequirement {
                min_build: 19041,
                max_build: None,
                editions: vec![],
            },
            valuation: RiskValuation {
                stability_risk: RiskLevel::Safe,
                performance_gain: 1,
                privacy_gain: 0,
                reversibility: Reversibility::Instant,
                broken_features: vec![],
                security: Default::default(),
            },
            actions: vec![primary_failing_action],
            gpu_vendor: None,
            unattend_safe: false,
            source_attribution: None,
            fallbacks: vec![vec![fallback_working_action]],
            prerequisites: Vec::new(),
            conflicts_with: Vec::new(),
        };

        // Execution should fail primary, attempt fallback #1, and succeed!
        let applied_count = apply_tweak_with(&tweak, &ledger, &sbx)
            .expect("Tweak application should succeed via fallback strategy");
        assert_eq!(applied_count, 1);

        // Verify fallback action took effect in sandbox backend
        let val = sbx.reg_get_dword_for_vendor(
            "HKLM",
            r"SOFTWARE\WinBlastTest\FallbackWorking",
            "FallbackApplied",
            None,
        );
        assert_eq!(val, Some(42));

        // Verify ledger recorded the fallback mutation
        let history = ledger.get_history().expect("History fetch failed");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].tweak_id, "test_fallback_tweak");
        assert_eq!(history[0].new_value, "42");
    }
}
