//! Named profiles in the window and the tray: save, rename, delete, and switch with a
//! confirmation. The data and the file are in `backup::named_profiles`; every change a switch
//! makes goes through the ledger (`apply_batch_with`, `undo_tweaks_of_batches_with`) on a worker.

use std::path::PathBuf;
use std::sync::Arc;

use crate::backup::named_profiles::{self, NamedProfile, ProfileError, ProfileStore, SwitchSets, TrayEntry};
use crate::backup::state_ledger::StateLedger;
use crate::core::i18n::TextKey;
use crate::executor::engine::{BatchReport, BatchUndo};
use crate::modes::thermal_modes::ThermalMode;
use crate::scanner::TweakState;
use crate::tools::automation::{fits_a_profile, too_hot_for_a_laptop, AutoTuneProfile};

use super::{spawn_guarded_worker, AppState, WorkerEvent};

/// Thermal mode a profile switches to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeChoice {
    Auto,
    Mode(ThermalMode),
}

impl ModeChoice {
    pub fn key(self) -> String {
        match self {
            ModeChoice::Auto => "Auto".into(),
            ModeChoice::Mode(m) => m.key().into(),
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        if key == "Auto" {
            return Some(ModeChoice::Auto);
        }
        ThermalMode::ALL.iter().chain([ThermalMode::Default].iter()).find(|m| m.key() == key).map(|m| ModeChoice::Mode(*m))
    }
}

/// Everything a switch would do, shown in the confirmation before anything changes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SwitchPlan {
    pub to: String,
    pub name: String,
    pub sets: SwitchSets,
    /// Left out on this laptop because they add heat.
    pub skipped_laptop: Vec<String>,
    /// Not in the catalog of this version (retired or renamed tweak).
    pub skipped_unknown: Vec<String>,
    /// Does not fit this PC (build, edition, graphics card, not applicable).
    pub skipped_unfit: Vec<String>,
    /// Not allowed in a profile now (Expert, app or feature removal, hidden in Easy mode).
    pub refused: Vec<String>,
    pub mode: Option<ModeChoice>,
}

impl SwitchPlan {
    /// The switch changes tweaks, so it needs the user's yes.
    pub fn changes_tweaks(&self) -> bool {
        !self.sets.apply.is_empty() || !self.sets.undo.is_empty()
    }
}

/// Result of a switch's worker.
#[derive(Debug)]
pub struct SwitchDone {
    pub plan: SwitchPlan,
    pub report: BatchReport,
    pub undo: BatchUndo,
    /// The switch did not finish (no undo history: nothing was changed; or the worker stopped).
    pub error: Option<String>,
}

/// State of the profiles area.
#[derive(Debug, Default)]
pub struct ProfilesPage {
    pub store: ProfileStore,
    pub path: PathBuf,
    /// The file could not be read: it is not written either.
    pub load_error: Option<String>,
    pub name_input: String,
    /// Save the current thermal mode with a new profile.
    pub with_mode: bool,
    /// Waiting for the user's yes in the confirmation dialog.
    pub pending: Option<SwitchPlan>,
    /// Picked while a scan runs: what is in effect is not known yet, so the plan waits for it.
    pub waiting: Option<String>,
    pub switching: bool,
    /// The last finished switch, for the result dialog.
    pub last: Option<SwitchDone>,
    /// Outcome of the last save, rename or delete.
    pub note: String,
}

impl ProfilesPage {
    /// Read the profiles next to `profile_path`; a new file starts with two presets.
    pub fn load(profile_path: &std::path::Path) -> Self {
        let path = named_profiles::path_next_to(profile_path);
        let (store, load_error) = match ProfileStore::load(&path) {
            Ok(Some(s)) => (s, None),
            Ok(None) => (ProfileStore::with_starting_profiles(), None),
            Err(e) => {
                tracing::warn!("named profiles unreadable, left as they are: {e}");
                (ProfileStore::default(), Some(e))
            }
        };
        Self { store, path, load_error, ..Default::default() }
    }
}

fn preset_key(p: AutoTuneProfile) -> TextKey {
    match p {
        AutoTuneProfile::GamingLowLatency => TextKey::AutoProfileGaming,
        AutoTuneProfile::ProAudioDpc => TextKey::AutoProfileAudio,
        AutoTuneProfile::WorkstationStability => TextKey::AutoProfileWorkstation,
        AutoTuneProfile::LaptopBatterySaving => TextKey::LaptopBatteryPreset,
    }
}

impl AppState {
    /// Name a profile shows: the user's, or for a starting profile its preset's.
    pub fn profile_name(&self, p: &NamedProfile) -> String {
        match (p.name.is_empty(), p.preset) {
            (true, Some(preset)) => self.tr(preset_key(preset)).to_string(),
            _ => p.name.clone(),
        }
    }

    /// Name of a thermal mode choice in the UI language.
    pub fn mode_choice_name(&self, m: ModeChoice) -> String {
        match m {
            ModeChoice::Auto => self.tr_x("ThermalAutoLabel", &[]),
            ModeChoice::Mode(m) => self.tr_x(&format!("ThermalMode{}", m.key()), &[]),
        }
    }

    /// The thermal mode in use now.
    pub fn current_mode_choice(&self) -> ModeChoice {
        if self.thermal_auto {
            ModeChoice::Auto
        } else {
            ModeChoice::Mode(self.thermal_mode)
        }
    }

    /// The tray's "Profiles" submenu (pure: from the stored profiles only).
    pub fn tray_profiles(&self) -> Vec<TrayEntry> {
        self.profiles.store.tray_entries(|p| self.profile_name(p))
    }

    /// The tweak ids the window would save now: the ticked ones that are not staged to be undone,
    /// plus the staged ones (as the `.wb0` export does).
    pub fn selection_for_profile(&self) -> Vec<String> {
        use super::StagedTransition;
        let mut ids: Vec<String> = self
            .selected_tweaks
            .iter()
            .filter(|id| self.staged_transitions.get(*id) != Some(&StagedTransition::StageRevert))
            .cloned()
            .collect();
        for (id, tr) in &self.staged_transitions {
            if *tr == StagedTransition::StageApply && !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        ids.sort();
        ids
    }

    /// A tweak a profile may hold now: not Expert, allowed in this mode, and no app or feature removal.
    fn may_store_in_profile(&self, id: &str) -> bool {
        self.tweaks.iter().find(|t| t.id == id).is_some_and(|t| self.may_pick_for_user(t) && fits_a_profile(t))
    }

    fn checked_name(&self, name: &str, except: Option<&str>) -> Result<String, ProfileError> {
        let name = named_profiles::clean_name(name)?;
        let taken = self
            .profiles
            .store
            .profiles
            .iter()
            .any(|p| Some(p.id.as_str()) != except && named_profiles::same_name(&self.profile_name(p), &name));
        if taken {
            return Err(ProfileError::NameTaken);
        }
        Ok(name)
    }

    fn name_error_text(&self, e: ProfileError) -> String {
        match e {
            ProfileError::EmptyName => self.tr_x("ProfileNameEmpty", &[]),
            ProfileError::NameTooLong => self.tr_x("ProfileNameTooLong", &[&named_profiles::NAME_MAX.to_string()]),
            ProfileError::NameTaken => self.tr_x("ProfileNameTaken", &[]),
            ProfileError::NotFound => self.tr_x("ProfileNotFound", &[]),
        }
    }

    /// Write the profiles; a file that could not be read is never overwritten.
    fn save_profiles(&mut self) -> bool {
        if let Some(e) = &self.profiles.load_error {
            self.profiles.note = self.tr_x("ProfileLoadError", &[e]);
            return false;
        }
        match self.profiles.store.save(&self.profiles.path) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("named profiles not saved: {e}");
                self.profiles.note = self.tr_x("ProfileSaveError", &[&e]);
                false
            }
        }
    }

    /// Save the ticked tweaks (and the thermal mode, if chosen) under the typed name. Tweaks a
    /// profile may not hold are left out and counted in the note.
    pub fn save_selection_as_profile(&mut self) -> Option<String> {
        let name = match self.checked_name(&self.profiles.name_input.clone(), None) {
            Ok(n) => n,
            Err(e) => {
                self.profiles.note = self.name_error_text(e);
                return None;
            }
        };
        let picked = self.selection_for_profile();
        let (ok, refused): (Vec<String>, Vec<String>) = picked.into_iter().partition(|id| self.may_store_in_profile(id));
        let mode = self.profiles.with_mode.then(|| self.current_mode_choice().key());
        if ok.is_empty() && mode.is_none() {
            self.profiles.note = if refused.is_empty() {
                self.tr_x("ProfileNothingToSave", &[])
            } else {
                self.tr_x("ProfileRefusedCount", &[&refused.len().to_string()])
            };
            return None;
        }
        let count = ok.len();
        let id = self.profiles.store.add(name.clone(), ok, None, mode);
        if !self.save_profiles() {
            let _ = self.profiles.store.delete(&id);
            return None;
        }
        let mut note = self.tr_x("ProfileSavedCount", &[&name, &count.to_string()]);
        if !refused.is_empty() {
            note.push(' ');
            note.push_str(&self.tr_x("ProfileRefusedCount", &[&refused.len().to_string()]));
        }
        self.profiles.note = note;
        self.profiles.name_input.clear();
        Some(id)
    }

    /// Save the chosen Auto-Tune preset as a profile: it follows the preset engine (laptop rule
    /// and Expert exclusion included) each time it is switched to.
    pub fn save_preset_as_profile(&mut self) -> Option<String> {
        let name = match self.checked_name(&self.profiles.name_input.clone(), None) {
            Ok(n) => n,
            Err(e) => {
                self.profiles.note = self.name_error_text(e);
                return None;
            }
        };
        let mode = self.profiles.with_mode.then(|| self.current_mode_choice().key());
        let id = self.profiles.store.add(name.clone(), Vec::new(), Some(self.selected_auto_tune_profile), mode);
        if !self.save_profiles() {
            let _ = self.profiles.store.delete(&id);
            return None;
        }
        self.profiles.note = self.tr_x("ProfileSavedPreset", &[&name, self.tr(preset_key(self.selected_auto_tune_profile))]);
        self.profiles.name_input.clear();
        Some(id)
    }

    /// Rename a profile to the typed name.
    pub fn rename_profile(&mut self, id: &str) -> bool {
        let name = match self.checked_name(&self.profiles.name_input.clone(), Some(id)) {
            Ok(n) => n,
            Err(e) => {
                self.profiles.note = self.name_error_text(e);
                return false;
            }
        };
        let Some(old) = self.profiles.store.get(id).map(|p| p.name.clone()) else {
            self.profiles.note = self.name_error_text(ProfileError::NotFound);
            return false;
        };
        if let Err(e) = self.profiles.store.rename(id, name.clone()) {
            self.profiles.note = self.name_error_text(e);
            return false;
        }
        if !self.save_profiles() {
            let _ = self.profiles.store.rename(id, old);
            return false;
        }
        self.profiles.note = self.tr_x("ProfileRenamed", &[&name]);
        self.profiles.name_input.clear();
        true
    }

    /// Delete a profile (the window asks first). Changes it made stay in effect and in the history.
    pub fn delete_profile(&mut self, id: &str) -> bool {
        let before = self.profiles.store.clone();
        let removed = match self.profiles.store.delete(id) {
            Ok(p) => p,
            Err(e) => {
                self.profiles.note = self.name_error_text(e);
                return false;
            }
        };
        if !self.save_profiles() {
            self.profiles.store = before;
            return false;
        }
        if self.profiles.pending.as_ref().is_some_and(|p| p.to == id) {
            self.profiles.pending = None;
        }
        self.profiles.note = self.tr_x("ProfileDeleted", &[&self.profile_name(&removed)]);
        true
    }

    /// What switching to profile `id` would do on this PC now.
    pub fn plan_profile_switch(&self, id: &str) -> Option<SwitchPlan> {
        let p = self.profiles.store.get(id)?;
        let mut plan = SwitchPlan { to: p.id.clone(), name: self.profile_name(p), ..Default::default() };
        plan.mode = p.mode.as_deref().and_then(ModeChoice::parse);
        let laptop = self.machine().laptop;
        let target: Vec<String> = match p.preset {
            Some(preset) => {
                let picks = self.preset_plan(preset);
                plan.skipped_laptop = picks.skipped_on_this_pc;
                picks.recommended_tweak_ids
            }
            None => {
                let mut target = Vec::new();
                for tid in &p.tweak_ids {
                    match self.tweaks.iter().find(|t| &t.id == tid) {
                        None => plan.skipped_unknown.push(tid.clone()),
                        Some(t) if !self.may_pick_for_user(t) || !fits_a_profile(t) => plan.refused.push(tid.clone()),
                        Some(t) if !self.is_tweak_compatible_and_applicable(t) => plan.skipped_unfit.push(tid.clone()),
                        Some(_) if laptop && too_hot_for_a_laptop(tid, None) => plan.skipped_laptop.push(tid.clone()),
                        Some(_) => target.push(tid.clone()),
                    }
                }
                target
            }
        };
        plan.sets = named_profiles::switch_sets(&self.profiles.store.owned, &target, |tid| {
            self.get_tweak_scan(tid).is_some_and(|r| r.current_state == TweakState::AlreadyOptimized)
        });
        Some(plan)
    }

    /// Pick a profile (tray or window). Its thermal mode switches at once; a switch that changes
    /// no tweak is then done. One that changes tweaks waits for the confirmation dialog. Returns
    /// `true` when the window has something to show: that dialog, the scan it waits for, or why not.
    pub fn request_profile_switch(&mut self, id: &str) -> bool {
        if self.profiles.switching || self.is_applying || self.is_rolling_back {
            self.set_status(self.tr_x("ProfileBusy", &[]));
            return true;
        }
        self.profiles.waiting = None;
        let needs_scan = !self.profiles.store.owned.is_empty()
            || self.profiles.store.get(id).is_some_and(|p| p.preset.is_some() || !p.tweak_ids.is_empty());
        if needs_scan && (self.is_scanning || self.scan_results.is_empty()) {
            self.profiles.pending = None;
            self.profiles.waiting = Some(id.to_string());
            self.start_scan();
            return true;
        }
        let Some(plan) = self.plan_profile_switch(id) else {
            self.set_status(self.name_error_text(ProfileError::NotFound));
            return true;
        };
        match plan.mode {
            Some(ModeChoice::Auto) if !self.thermal_auto => self.set_thermal_auto(true),
            Some(ModeChoice::Mode(m)) if self.thermal_auto || self.thermal_mode != m => self.select_thermal_mode(m),
            _ => {}
        }
        if plan.changes_tweaks() {
            self.show_batch_report = false;
            self.profiles.pending = Some(plan);
            return true;
        }
        self.profiles.pending = None;
        let keep: Vec<String> = Vec::new();
        self.profiles.store.record_switch(&plan.to, &plan.sets, None, &keep, &keep, &keep);
        let saved = self.save_profiles();
        let text = if saved { self.tr_x("ProfileSwitched", &[&plan.name]) } else { self.profiles.note.clone() };
        self.set_status(text);
        !saved
    }

    /// A scan finished: go on with the profile picked while it ran.
    pub(super) fn resume_profile_switch(&mut self) {
        if let Some(id) = self.profiles.waiting.take() {
            self.request_profile_switch(&id);
        }
    }

    /// "No" in the confirmation dialog: nothing more changes.
    pub fn cancel_profile_switch(&mut self) {
        self.profiles.waiting = None;
        self.profiles.pending = None;
    }

    /// "Yes" in the confirmation dialog: undo what earlier switches applied and the new profile
    /// does not hold, then apply its tweaks, as one ledger batch, on a worker.
    pub fn confirm_profile_switch(&mut self) {
        if self.profiles.switching || self.is_applying || self.is_rolling_back || !self.in_flight_tweaks.is_empty() {
            self.set_status(self.tr_x("ProfileBusy", &[]));
            return;
        }
        let Some(plan) = self.profiles.pending.take() else { return };
        self.profiles.switching = true;
        self.is_applying = true;
        self.progress_message = Some(self.tr(TextKey::ProgressBarApplying).to_string());
        let backend = Arc::clone(&self.backend);
        let tweaks = Arc::clone(&self.tweaks);
        let ledger_path = self.ledger_path.clone();
        let failed_plan = plan.clone();
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            move |msg| {
                WorkerEvent::ProfileSwitched(Box::new(SwitchDone {
                    plan: failed_plan,
                    report: BatchReport::default(),
                    undo: BatchUndo::default(),
                    error: Some(format!("worker stopped: {msg}")),
                }))
            },
            move |tx| {
                let mut done = SwitchDone { plan, report: BatchReport::default(), undo: BatchUndo::default(), error: None };
                match StateLedger::new(&ledger_path) {
                    // Without the undo history nothing is changed.
                    Err(e) => done.error = Some(e.to_string()),
                    Ok(ledger) => {
                        match crate::executor::engine::undo_tweaks_of_batches_with(&done.plan.sets.undo, &ledger, &*backend) {
                            Ok(u) => done.undo = u,
                            Err(e) => {
                                let why = e.to_string();
                                done.undo.failed = done.plan.sets.undo.iter().map(|(t, _)| (t.clone(), why.clone())).collect();
                            }
                        }
                        done.report = crate::executor::engine::apply_batch_with(&done.plan.sets.apply, &tweaks, &ledger, &*backend);
                    }
                }
                let ids: Vec<String> =
                    done.plan.sets.apply.iter().cloned().chain(done.plan.sets.undo.iter().map(|(t, _)| t.clone())).collect();
                let changed: Vec<_> = tweaks.iter().filter(|t| ids.contains(&t.id)).collect();
                let outcome = crate::executor::live_effect::refresh(&changed, &*backend);
                let _ = tx.send(WorkerEvent::ProfileSwitched(Box::new(done)));
                let _ = tx.send(WorkerEvent::LiveRefreshed { ids, outcome, skipped: 0 });
            },
        );
    }

    pub(super) fn on_profile_switched(&mut self, done: SwitchDone) {
        use crate::executor::engine::TweakOutcome;
        self.profiles.switching = false;
        self.is_applying = false;
        self.progress = self.optimization_progress();
        self.progress_message = None;
        let text = if let Some(e) = &done.error {
            self.tr_x("ProfileSwitchFailed", &[&done.plan.name, e])
        } else {
            let applied: Vec<String> = done
                .report
                .results
                .iter()
                .filter(|(_, o)| matches!(o, TweakOutcome::Applied { .. }))
                .map(|(id, _)| id.clone())
                .collect();
            let failed: Vec<String> = done.undo.failed.iter().map(|(t, _)| t.clone()).collect();
            let batch = (!done.report.batch_id.is_empty()).then_some(done.report.batch_id.as_str());
            self.profiles.store.record_switch(&done.plan.to, &done.plan.sets, batch, &applied, &done.undo.undone, &failed);
            let saved = self.save_profiles();
            for id in &applied {
                self.guard_ignored.remove(id);
            }
            if saved { self.tr_x("ProfileSwitched", &[&done.plan.name]) } else { self.profiles.note.clone() }
        };
        self.set_status(text.clone());
        // Shown again after the scan below, which replaces the line.
        self.live_note = Some(text);
        // The result dialog shows the batch and what was undone.
        self.last_batch_report = Some(done.report.clone());
        self.show_batch_report = true;
        self.profiles.last = Some(done);
        self.refresh_ledger();
        self.force_scan();
    }
}
