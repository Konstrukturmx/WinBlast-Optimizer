//! Windows settings page: state and background work. All reading and writing happens on workers;
//! the UI thread only sees finished results.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use crate::backup::state_ledger::StateLedger;
use crate::backend::SystemBackend;
use crate::core::extra_i18n::trf;
use crate::core::i18n::{I18n, Language};
use crate::core::wintune_catalog::{
    self as wt, Kind, Page, Restart, SettingDefinition, SettingRisk, SettingValue, SettingValues,
};
use crate::core::wintune_i18n as texts;
use crate::executor::wintune_engine as engine;
use crate::hardware::power::PowerSettingInfo;
use crate::hardware::parking;
use crate::modes::thermal_modes::LEDGER_ID as THERMAL_ID;
use crate::scanner::wintune_scanner::{scan_setting, Blocked, SettingScan, SettingState};

use super::{spawn_guarded_worker, AppState, WorkerEvent};

/// Usual times offered for time settings, in seconds (0 = never).
pub const TIME_CHOICES: [u32; 16] = [
    0, 60, 120, 180, 300, 600, 900, 1200, 1500, 1800, 2700, 3600, 7200, 10800, 14400, 18000,
];

/// Live state of one setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingLive {
    pub scan: SettingScan,
    /// Allowed values, for power settings.
    pub power: Option<PowerSettingInfo>,
}

/// Everything the page shows, read in one go.
#[derive(Debug, Clone, Default)]
pub struct WinTuneData {
    pub live: HashMap<String, SettingLive>,
    /// Settings with open undo entries.
    pub changed: HashSet<String>,
    /// Other things that changed the same values and are still active.
    pub owners: HashMap<String, Vec<String>>,
    /// Services that need the ones a setting changes.
    pub dependents: HashMap<String, Vec<String>>,
    /// Factory defaults of power settings in the active plan.
    pub defaults: HashMap<String, (u32, u32)>,
    pub plan: String,
    pub has_battery: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WinTuneFilter {
    #[default]
    All,
    Changed,
    Differs,
    Restart,
}

/// What a worker did.
#[derive(Debug)]
pub enum WinTuneOutcome {
    Set { id: String, result: Result<usize, String> },
    Undone { id: String, result: Result<Option<usize>, String> },
    /// `(applied ids, (id, reason))` of a bulk action.
    Bulk { applied: Vec<String>, failed: Vec<(String, String)> },
    /// The worker stopped unexpectedly.
    Crashed(String),
}

#[derive(Debug, Default)]
pub struct WinTuneState {
    pub data: WinTuneData,
    pub loaded: bool,
    pub scanning: bool,
    /// Setting being changed, or `""` for a bulk action.
    pub busy: Option<String>,
    pub page: Option<Page>,
    pub query: String,
    pub filter: WinTuneFilter,
    pub expanded: Option<String>,
    /// Change waiting for the user's confirmation.
    pub confirm: Option<(String, SettingValue)>,
    /// Risky values of an imported profile; each gets its own confirmation, one after another.
    pub confirm_queue: VecDeque<(String, SettingValue)>,
    pub errors: HashMap<String, String>,
    /// Changed in this session and not effective before a restart of some kind.
    pub restart: HashSet<String>,
    /// Settings of an imported profile, waiting for the user's decision.
    pub import: Option<SettingValues>,
    /// Number of the last worker started, and of the worker whose readings are shown.
    pub generation: u64,
    pub shown_generation: u64,
}

impl WinTuneState {
    /// Take a worker's readings unless a worker started later already delivered its own. A scan
    /// may still run when a change starts; its older readings must not replace the newer ones.
    pub fn accept_data(&mut self, generation: u64, data: WinTuneData) -> bool {
        if generation < self.shown_generation {
            return false;
        }
        self.data = data;
        self.shown_generation = generation;
        self.loaded = true;
        true
    }

    pub fn page(&self) -> Page {
        self.page.unwrap_or(Page::Update)
    }
}

/// Every page in tab order.
pub const PAGES: [(Page, &str); 6] = [
    (Page::Update, "WtPageUpdate"),
    (Page::Power, "WtPagePower"),
    (Page::Privacy, "WtPagePrivacy"),
    (Page::Notify, "WtPageNotify"),
    (Page::Sound, "WtPageSound"),
    (Page::Gaming, "WtPageGaming"),
];

fn read_data(backend: &dyn SystemBackend, ledger_path: &std::path::Path) -> WinTuneData {
    let mut live: HashMap<String, SettingLive> = wt::catalog()
        .iter()
        .map(|d| {
            let power = d.power.as_ref().map(|p| backend.power_setting_info(&p.subgroup, &p.setting));
            (d.id.clone(), SettingLive { scan: scan_setting(d, backend), power })
        })
        .collect();
    let scheme = backend.get_active_power_scheme().unwrap_or_default();
    let mut owners = HashMap::new();
    let changed = match StateLedger::new(ledger_path) {
        Ok(l) => {
            let history = l.get_history().unwrap_or_default();
            for d in wt::catalog() {
                let others = engine::other_owners(d, &scheme, &history);
                if others.iter().any(|o| o == THERMAL_ID) {
                    if let Some(s) = live.get_mut(&d.id) {
                        s.scan.blocked.get_or_insert(Blocked::CoolingMode);
                    }
                }
                let shown: Vec<String> = others.into_iter().filter(|o| o != THERMAL_ID).collect();
                if !shown.is_empty() {
                    owners.insert(d.id.clone(), shown);
                }
            }
            changed_ids(&l)
        }
        Err(e) => {
            tracing::warn!("undo history not readable for the settings page: {e}");
            HashSet::new()
        }
    };
    let defaults = wt::catalog()
        .iter()
        .filter_map(|d| {
            let p = d.power.as_ref()?;
            Some((d.id.clone(), backend.power_setting_default(&scheme, &p.subgroup, &p.setting)?))
        })
        .collect();
    let plan = backend
        .list_power_schemes()
        .into_iter()
        .find(|p| p.is_active)
        .map(|p| p.friendly_name)
        .unwrap_or_default();
    let services: Vec<&str> = wt::catalog().iter().flat_map(|d| d.services()).collect();
    let needed = backend.service_dependents(&services);
    let dependents = wt::catalog()
        .iter()
        .filter_map(|d| {
            let own = d.services();
            let mut names: Vec<String> = own
                .iter()
                .filter_map(|s| needed.get(&s.to_lowercase()))
                .flatten()
                .filter(|n| !own.iter().any(|o| o.eq_ignore_ascii_case(n)))
                .cloned()
                .collect();
            names.sort();
            names.dedup();
            (!names.is_empty()).then(|| (d.id.clone(), names))
        })
        .collect();
    // Unknown hardware shows both columns rather than hiding one.
    let has_battery = backend.power_capabilities().is_none_or(|c| c.battery);
    WinTuneData { live, changed, owners, dependents, defaults, plan, has_battery }
}

fn changed_ids(ledger: &StateLedger) -> HashSet<String> {
    ledger
        .get_history()
        .unwrap_or_default()
        .into_iter()
        .filter(|e| !e.rolled_back && e.is_reversible())
        .filter_map(|e| e.tweak_id.strip_prefix(wt::LEDGER_PREFIX).map(String::from))
        .collect()
}

/// Whether the live state already is `want` (a side that is not part of `want` is ignored).
pub fn satisfies(state: &SettingState, want: &SettingValue) -> bool {
    match (state, want) {
        (SettingState::Option(a), SettingValue::Option(b)) => a == b,
        (SettingState::Power { ac, dc }, SettingValue::Power { ac: wa, dc: wd }) => {
            (wa.is_none() || ac == wa) && (wd.is_none() || dc == wd)
        }
        _ => false,
    }
}

/// A time in the user's language.
pub fn time_label(secs: u32, lang: Language) -> String {
    match secs {
        0 => trf(lang, "WtNever", &[]),
        s if s % 3600 == 0 => trf(lang, "WtHours", &[&(s / 3600).to_string()]),
        s if s % 60 == 0 => trf(lang, "WtMinutes", &[&(s / 60).to_string()]),
        s => trf(lang, "WtSeconds", &[&s.to_string()]),
    }
}

/// One power value as text.
pub fn power_label(
    def: &SettingDefinition,
    info: Option<&PowerSettingInfo>,
    v: u32,
    lang: Language,
) -> String {
    if def.power.as_ref().is_some_and(|p| p.time) {
        return time_label(v, lang);
    }
    let Some(info) = info else { return v.to_string() };
    if let Some((_, name)) = info.choices.iter().find(|(c, _)| *c == v) {
        return name.clone();
    }
    format!("{v} {}", info.unit).trim().to_string()
}

impl AppState {
    /// True while a settings change must not be started.
    pub fn wintune_locked(&self) -> bool {
        self.wintune.busy.is_some() || self.is_applying || self.is_rolling_back
    }

    /// Read every setting in the background.
    pub fn scan_wintune_async(&mut self) {
        if self.wintune.scanning || self.wintune.busy.is_some() {
            return;
        }
        self.wintune.scanning = true;
        self.spawn_wintune(|_, _, _| None);
    }

    /// Run `work` on a worker, then read everything again.
    fn spawn_wintune(
        &mut self,
        work: impl FnOnce(&dyn SystemBackend, &StateLedger, Language) -> Option<WinTuneOutcome>
            + Send
            + 'static,
    ) {
        let backend = Arc::clone(&self.backend);
        let path = self.ledger_path.clone();
        let lang = self.language;
        self.wintune.generation += 1;
        let generation = self.wintune.generation;
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| WorkerEvent::WinTune {
                generation,
                data: None,
                outcome: Some(WinTuneOutcome::Crashed(msg)),
            },
            move |tx| {
                let outcome = match StateLedger::new(&path) {
                    Ok(l) => work(&*backend, &l, lang),
                    Err(e) => Some(WinTuneOutcome::Crashed(e.to_string())),
                };
                let data = Some(Box::new(read_data(&*backend, &path)));
                let _ = tx.send(WorkerEvent::WinTune { generation, data, outcome });
            },
        );
    }

    /// Change a setting. Expert and security settings wait for [`Self::confirm_wintune`].
    pub fn set_wintune(&mut self, id: &str, value: SettingValue) {
        let Some(def) = wt::find(id) else { return };
        if self.wintune_locked() {
            return;
        }
        let already = self.wintune.data.live.get(id).is_some_and(|l| satisfies(&l.scan.state, &value));
        if already {
            return;
        }
        if def.risk_of(&value) != SettingRisk::Normal {
            self.wintune.confirm = Some((id.to_string(), value));
            return;
        }
        self.start_set_wintune(id.to_string(), value);
    }

    /// Answer to the confirmation dialog.
    pub fn confirm_wintune(&mut self, yes: bool) {
        if let Some((id, value)) = self.wintune.confirm.take() {
            if yes && !self.wintune_locked() {
                self.start_set_wintune(id, value);
                return; // the next question comes when this change is done
            }
        }
        self.ask_next_wintune();
    }

    /// Ask about the next risky imported value that is not already set.
    fn ask_next_wintune(&mut self) {
        if self.wintune.confirm.is_some() || self.wintune.busy.is_some() {
            return;
        }
        while let Some((id, value)) = self.wintune.confirm_queue.pop_front() {
            let usable = self.wintune.data.live.get(&id).is_some_and(|l| {
                l.scan.blocked.is_none()
                    && !matches!(l.scan.state, SettingState::NotApplicable(_))
                    && !satisfies(&l.scan.state, &value)
            });
            if usable {
                self.wintune.confirm = Some((id, value));
                return;
            }
        }
    }

    /// Forget unanswered questions (the page was left).
    pub fn drop_wintune_questions(&mut self) {
        self.wintune.confirm = None;
        self.wintune.confirm_queue.clear();
    }

    fn start_set_wintune(&mut self, id: String, value: SettingValue) {
        let Some(def) = wt::find(&id) else { return };
        self.wintune.errors.remove(&id);
        self.wintune.busy = Some(id.clone());
        self.spawn_wintune(move |b, l, lang| {
            let result = engine::apply_setting(def, &value, l, b)
                .map_err(|e| texts::error_text(&e, lang));
            if result.is_ok() && def.touches_hkcu() {
                b.broadcast_shell_settings_changed();
            }
            Some(WinTuneOutcome::Set { id, result })
        });
    }

    /// One side of a power setting, from a list position or a typed number.
    pub fn set_wintune_power(&mut self, id: &str, dc: bool, value: u32) {
        let v = if dc {
            SettingValue::Power { ac: None, dc: Some(value) }
        } else {
            SettingValue::Power { ac: Some(value), dc: None }
        };
        self.set_wintune(id, v);
    }

    /// A typed number; anything that is not a whole number is explained, not guessed.
    pub fn set_wintune_number(&mut self, id: &str, dc: bool, text: &str) {
        match text.trim().parse::<u32>() {
            Ok(v) => self.set_wintune_power(id, dc, v),
            Err(_) => {
                let msg = trf(self.language, "WtNotANumber", &[]);
                self.wintune.errors.insert(id.to_string(), msg);
            }
        }
    }

    /// Change a number by whole steps, inside its range.
    pub fn step_wintune(&mut self, id: &str, dc: bool, steps: i32) {
        let Some(live) = self.wintune.data.live.get(id) else { return };
        let SettingState::Power { ac, dc: dc_v } = &live.scan.state else { return };
        let Some(cur) = (if dc { *dc_v } else { *ac }) else { return };
        let Some(info) = &live.power else { return };
        let (min, max) = info.range.unwrap_or((0, u32::MAX));
        let delta = i64::from(steps) * i64::from(info.step.max(1));
        let next = (i64::from(cur) + delta).clamp(i64::from(min), i64::from(max));
        if let Ok(v) = u32::try_from(next) {
            self.set_wintune_power(id, dc, v);
        }
    }

    /// The value Windows ships with, as far as it is known.
    pub fn wintune_default(&self, def: &SettingDefinition) -> Option<SettingValue> {
        if let Some(d) = &def.default {
            return Some(SettingValue::Option(d.clone()));
        }
        let (ac, dc) = *self.wintune.data.defaults.get(&def.id)?;
        let dc = self.wintune.data.has_battery.then_some(dc);
        Some(SettingValue::Power { ac: Some(ac), dc })
    }

    /// Put a setting back to what it was before WinBlast changed it.
    pub fn undo_wintune(&mut self, id: &str) {
        let Some(def) = wt::find(id) else { return };
        if self.wintune_locked() {
            return;
        }
        let id = id.to_string();
        self.wintune.errors.remove(&id);
        self.wintune.busy = Some(id.clone());
        self.spawn_wintune(move |b, l, lang| {
            let result =
                engine::undo_setting(def, l, b).map_err(|e| texts::error_text(&e, lang));
            if result.is_ok() && def.touches_hkcu() {
                b.broadcast_shell_settings_changed();
            }
            Some(WinTuneOutcome::Undone { id, result })
        });
    }

    /// Recommended values of the open page that can be applied without a confirmation.
    pub fn wintune_recommended(&self) -> SettingValues {
        let page = self.wintune.page();
        wt::catalog()
            .iter()
            .filter(|d| d.page == page)
            .filter_map(|d| Some((d, d.recommended_value()?)))
            .filter(|(d, want)| d.risk_of(want) == SettingRisk::Normal)
            .filter(|(d, want)| {
                self.wintune.data.live.get(&d.id).is_some_and(|l| {
                    l.scan.blocked.is_none()
                        && !matches!(
                            l.scan.state,
                            SettingState::NotApplicable(_) | SettingState::Unreadable(_)
                        )
                        && !satisfies(&l.scan.state, want)
                })
            })
            .map(|(d, v)| (d.id.clone(), v))
            .collect()
    }

    pub fn apply_wintune_recommended(&mut self) {
        let values = self.wintune_recommended();
        self.apply_wintune_bulk(values);
    }

    fn apply_wintune_bulk(&mut self, values: SettingValues) {
        if values.is_empty() || self.wintune_locked() {
            return;
        }
        for id in values.keys() {
            self.wintune.errors.remove(id);
        }
        self.wintune.busy = Some(String::new());
        self.spawn_wintune(move |b, l, lang| {
            let r = engine::apply_imported(wt::catalog(), &values, l, b);
            if !r.applied.is_empty() {
                b.broadcast_shell_settings_changed();
            }
            let failed =
                r.failed.into_iter().map(|(id, e)| (id, texts::error_text(&e, lang))).collect();
            Some(WinTuneOutcome::Bulk { applied: r.applied, failed })
        });
    }

    /// Decide about the settings of an imported profile.
    pub fn finish_wintune_import(&mut self, apply: bool) {
        if apply && self.wintune_locked() {
            return;
        }
        if let Some(values) = self.wintune.import.take() {
            if apply {
                let (known, _) = wt::split_known(wt::catalog(), &values);
                let (normal, risky): (SettingValues, SettingValues) =
                    known.into_iter().partition(|(id, v)| {
                        wt::find(id).is_some_and(|d| d.risk_of(v) == SettingRisk::Normal)
                    });
                self.wintune.confirm_queue = risky.into_iter().collect();
                if normal.is_empty() {
                    self.ask_next_wintune();
                } else {
                    self.apply_wintune_bulk(normal);
                }
            }
        }
    }

    /// Settings WinBlast changed, with their current values (for profiles and the Setup file).
    /// Reads the system directly, so it is right even if the page was never opened.
    pub fn changed_wintune_values(&self) -> SettingValues {
        let Ok(ledger) = StateLedger::new(&self.ledger_path) else {
            return SettingValues::new();
        };
        changed_ids(&ledger)
            .into_iter()
            .filter_map(|id| {
                let v = scan_setting(wt::find(&id)?, &*self.backend).state.value()?;
                Some((id, v))
            })
            .collect()
    }

    /// Apply a worker's result to the state.
    pub(super) fn on_wintune_event(
        &mut self,
        generation: u64,
        data: Option<Box<WinTuneData>>,
        outcome: Option<WinTuneOutcome>,
    ) {
        self.wintune.scanning = false;
        if let Some(d) = data {
            self.wintune.accept_data(generation, *d);
        }
        let Some(outcome) = outcome else { return };
        self.wintune.busy = None;
        let lang = self.language;
        let is_parking = |id: &str| {
            wt::find(id).and_then(|d| d.power.as_ref()).is_some_and(|p| {
                [parking::CPMINCORES, parking::CPMAXCORES].contains(&p.setting.as_str())
            })
        };
        let touched_parking = match &outcome {
            WinTuneOutcome::Set { id, .. } | WinTuneOutcome::Undone { id, .. } => is_parking(id),
            WinTuneOutcome::Bulk { applied, .. } => applied.iter().any(|id| is_parking(id)),
            WinTuneOutcome::Crashed(_) => false,
        };
        let name = |id: &str| wt::find(id).map_or(id.to_string(), |d| texts::title(d, lang).into());
        let msg = match outcome {
            WinTuneOutcome::Set { id, result: Ok(n) } => {
                if n > 0 {
                    self.note_wintune_restart(&id);
                }
                trf(lang, if n > 0 { "WtApplied" } else { "WtUnchanged" }, &[&name(&id)])
            }
            WinTuneOutcome::Undone { id, result: Ok(Some(_)) } => {
                self.note_wintune_restart(&id);
                trf(lang, "WtUndone", &[&name(&id)])
            }
            WinTuneOutcome::Undone { id, result: Ok(None) } => {
                trf(lang, "WtNothingToUndo", &[&name(&id)])
            }
            WinTuneOutcome::Set { id, result: Err(e) }
            | WinTuneOutcome::Undone { id, result: Err(e) } => {
                let m = trf(lang, "WtFailed", &[&name(&id), &e]);
                self.wintune.errors.insert(id, e);
                m
            }
            WinTuneOutcome::Bulk { applied, failed } => {
                let m = trf(
                    lang,
                    "WtBulkDone",
                    &[&applied.len().to_string(), &failed.len().to_string()],
                );
                for id in &applied {
                    self.note_wintune_restart(id);
                }
                self.wintune.errors.extend(failed);
                m
            }
            WinTuneOutcome::Crashed(e) => e,
        };
        self.set_status(msg);
        self.refresh_ledger();
        if touched_parking && !self.core_parking_inflight {
            self.refresh_core_parking();
        }
        self.ask_next_wintune();
    }

    fn note_wintune_restart(&mut self, id: &str) {
        if wt::find(id).is_some_and(|d| d.restart != Restart::None) {
            self.wintune.restart.insert(id.to_string());
        }
    }

    /// Settings of the open page that pass search and filter, and how many this PC does not have.
    pub fn wintune_visible(&self) -> (Vec<&'static SettingDefinition>, usize) {
        let st = &self.wintune;
        let q = I18n::fold_search_str(st.query.trim());
        let mut hidden = 0usize;
        let rows = wt::catalog()
            .iter()
            // A search looks through every page.
            .filter(|d| !q.is_empty() || d.page == st.page())
            .filter(|d| {
                let missing = st
                    .data
                    .live
                    .get(&d.id)
                    .is_some_and(|l| matches!(l.scan.state, SettingState::NotApplicable(_)));
                // A changed setting stays visible: it must stay undoable.
                let hide = missing && !st.data.changed.contains(&d.id);
                hidden += usize::from(hide);
                !hide
            })
            .filter(|d| match st.filter {
                WinTuneFilter::All => true,
                WinTuneFilter::Changed => st.data.changed.contains(&d.id),
                WinTuneFilter::Restart => st.restart.contains(&d.id),
                WinTuneFilter::Differs => d.recommended_value().is_some_and(|want| {
                    st.data.live.get(&d.id).is_some_and(|l| !satisfies(&l.scan.state, &want))
                }),
            })
            .filter(|d| {
                q.is_empty()
                    || [texts::title(d, self.language), texts::text(d, self.language), &d.title, &d.id]
                        .iter()
                        .any(|s| I18n::fold_search_str(s).contains(&q))
            })
            .collect();
        (rows, hidden)
    }

    /// A value of a setting as the user reads it.
    pub fn wintune_value_text(&self, def: &SettingDefinition, v: &SettingValue) -> String {
        let lang = self.language;
        match v {
            SettingValue::Option(o) => {
                def.option(o).map_or(o.clone(), |op| texts::option(def, op, lang).to_string())
            }
            SettingValue::Power { ac, dc } => {
                let info = self.wintune.data.live.get(&def.id).and_then(|l| l.power.as_ref());
                let side = |v: u32, key: &str| {
                    format!("{}: {}", trf(lang, key, &[]), power_label(def, info, v, lang))
                };
                [ac.map(|v| side(v, "WtPluggedIn")), dc.map(|v| side(v, "WtOnBattery"))]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ")
            }
        }
    }
}

/// Whether a setting is a list (as opposed to a typed number).
pub fn is_list(def: &SettingDefinition, info: Option<&PowerSettingInfo>) -> bool {
    def.kind == Kind::Choice
        || def.power.as_ref().is_some_and(|p| p.time)
        || info.is_some_and(|i| !i.choices.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_readings_never_replace_newer_ones() {
        let mut st = WinTuneState::default();
        // A change (worker 2) finishes before the scan that was already running (worker 1).
        assert!(st.accept_data(2, WinTuneData::default()));
        assert!(st.loaded);
        assert!(!st.accept_data(1, WinTuneData::default()), "the older scan is dropped");
        assert_eq!(st.shown_generation, 2);
        assert!(st.accept_data(3, WinTuneData::default()));
        assert_eq!(st.shown_generation, 3);
    }
}
