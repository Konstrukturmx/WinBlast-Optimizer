//! The questions of the very first start: what this PC is for, how careful to be, and whether
//! WinBlast starts at sign-in. The answers pick a preset of the one preset engine; the user then
//! sees every value that would change. Nothing changes before `first_start_apply`.

use std::sync::Arc;

use crate::core::risk::{RiskLevel, TweakAction, TweakDefinition};
use crate::scanner::TweakState;
use crate::tools::automation::AutoTuneProfile;

use super::{spawn_guarded_worker, AppState, WorkerEvent};

/// What the PC is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Usage {
    Gaming,
    Work,
    #[default]
    Everyday,
}

impl Usage {
    pub const ALL: [Usage; 3] = [Usage::Gaming, Usage::Work, Usage::Everyday];

    /// The preset for this answer. "Everyday" is the preset without anything that adds heat.
    pub fn profile(self) -> AutoTuneProfile {
        match self {
            Usage::Gaming => AutoTuneProfile::GamingLowLatency,
            Usage::Work => AutoTuneProfile::WorkstationStability,
            Usage::Everyday => AutoTuneProfile::LaptopBatterySaving,
        }
    }
}

/// How much of the preset is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Care {
    /// Only tweaks rated safe that switch no feature off.
    #[default]
    Careful,
    /// The whole preset.
    Balanced,
}

impl Care {
    pub const ALL: [Care; 2] = [Care::Careful, Care::Balanced];

    fn takes(self, t: &TweakDefinition) -> bool {
        match self {
            Care::Careful => t.valuation.stability_risk == RiskLevel::Safe && t.valuation.broken_features.is_empty(),
            Care::Balanced => true,
        }
    }
}

/// Which part of the dialog is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    Closed,
    Questions,
    /// The list of changes; empty while the scan runs.
    Preview,
}

#[derive(Debug, Clone, Default)]
pub struct FirstStart {
    /// Saved: the questions were answered or skipped.
    pub done: bool,
    pub step: Step,
    pub usage: Usage,
    pub care: Care,
    pub autostart: bool,
    /// The preview waits for the scan.
    pub waiting: bool,
    /// The tweaks in the preview; exactly these are applied.
    pub plan: Vec<String>,
    /// What Windows has now for each action of `plan`, in order; empty while it is read.
    pub now: Vec<String>,
    gen: u64,
}

impl FirstStart {
    /// No questions: they were answered, or this state has no settings file (tests, command line).
    pub(super) fn finished() -> Self {
        Self { done: true, ..Default::default() }
    }
}

impl AppState {
    /// Called once with the saved setting: opens the questions on the very first start.
    pub fn set_first_start_done(&mut self, done: bool) {
        self.first_start.done = done;
        self.first_start.step = if done { Step::Closed } else { Step::Questions };
    }

    /// "Show the changes": scan if there is no scan yet, then list what the answers would change.
    pub fn first_start_preview(&mut self) {
        if self.first_start.step != Step::Questions {
            return;
        }
        self.first_start.step = Step::Preview;
        self.first_start.plan.clear();
        self.first_start.now.clear();
        self.first_start.waiting = true;
        if self.scan_results.is_empty() {
            // Joins the scan of the program start if that one still runs.
            self.start_scan();
        } else if !self.is_scanning {
            self.resume_first_start();
        }
    }

    /// A scan finished: fill the preview that waits for it.
    pub(super) fn resume_first_start(&mut self) {
        if !std::mem::take(&mut self.first_start.waiting) {
            return;
        }
        let care = self.first_start.care;
        let mut plan = self.preset_plan(self.first_start.usage.profile()).recommended_tweak_ids;
        plan.retain(|id| {
            self.tweaks.iter().find(|t| &t.id == id).is_some_and(|t| care.takes(t))
                && self.get_tweak_scan(id).is_some_and(|r| r.current_state != TweakState::AlreadyOptimized)
                && !self.instant_skips(id)
        });
        self.first_start.plan = plan;
        self.read_first_start_now();
    }

    /// The scan the preview waits for failed: back to the questions (the status says why).
    pub(super) fn fail_first_start(&mut self) {
        if std::mem::take(&mut self.first_start.waiting) {
            self.first_start.step = Step::Questions;
        }
    }

    /// The tweaks of the preview with their actions, in order.
    pub fn first_start_tweaks(&self) -> impl Iterator<Item = &TweakDefinition> {
        self.first_start.plan.iter().filter_map(|id| self.tweaks.iter().find(|t| &t.id == id))
    }

    fn read_first_start_now(&mut self) {
        self.first_start.gen += 1;
        let gen = self.first_start.gen;
        let work: Vec<(TweakAction, Option<String>)> = self
            .first_start_tweaks()
            .flat_map(|t| t.actions.iter().map(|a| (a.clone(), t.gpu_vendor.clone())))
            .collect();
        if work.is_empty() {
            return;
        }
        let lang = self.language;
        let backend = Arc::clone(&self.backend);
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| WorkerEvent::StatusUpdate(format!("Preview reader stopped: {msg}")),
            move |tx| {
                let texts = super::preview_now_texts(&*backend, lang, &work);
                let _ = tx.send(WorkerEvent::FirstStartNow { gen, texts });
            },
        );
    }

    pub(super) fn set_first_start_now(&mut self, gen: u64, texts: Vec<String>) {
        if gen == self.first_start.gen {
            self.first_start.now = texts;
        }
    }

    /// "Back": the answers can be changed.
    pub fn first_start_back(&mut self) {
        if self.first_start.step == Step::Preview {
            self.first_start.step = Step::Questions;
            self.first_start.waiting = false;
            self.first_start.plan.clear();
            self.first_start.now.clear();
            self.first_start.gen += 1;
        }
    }

    /// "Skip" (or an empty preview closed): nothing changes, and the questions do not come back.
    pub fn first_start_skip(&mut self) {
        self.first_start = FirstStart { gen: self.first_start.gen + 1, ..FirstStart::finished() };
    }

    /// "Apply": exactly the tweaks of the preview, through the undo history.
    pub fn first_start_apply(&mut self) {
        if self.first_start.step != Step::Preview || self.first_start.waiting || self.is_running_automation {
            return;
        }
        let profile = self.first_start.usage.profile();
        let plan = std::mem::take(&mut self.first_start.plan);
        self.first_start_skip();
        if !plan.is_empty() {
            self.apply_profile_tweaks(profile, plan);
        }
    }
}
