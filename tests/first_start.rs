//! The questions of the very first start (2.0 M4): shown once, change nothing before "Apply", and
//! apply exactly the list the user saw. Headless, sandboxed backend.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model};
use winblast0::app::first_start::{Care, Step, Usage};
use winblast0::app::AppState;
use winblast0::backend::SandboxEnv;
use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::risk::{load_embedded_rules, RiskLevel};
use winblast0::core::settings::UserSettings;
use winblast0::ui_slint::bridge::{apply_settings, SlintBridge};
use winblast0::ui_slint::{FirstStartStore, MainWindow};

struct Harness {
    window: MainWindow,
    state: Rc<RefCell<AppState>>,
    bridge: Rc<SlintBridge>,
}

impl Harness {
    /// A start with these settings, before any scan.
    fn start(settings: &UserSettings) -> Self {
        i_slint_backend_testing::init_no_event_loop();
        let sbx = Arc::new(SandboxEnv::new());
        sbx.seed_all_tweaks(&load_embedded_rules());
        let mut st = AppState::new_with_backend(sbx);
        apply_settings(&mut st, settings);
        let window = MainWindow::new().expect("MainWindow");
        let state = Rc::new(RefCell::new(st));
        let bridge = SlintBridge::new_ephemeral(window.clone_strong(), state.clone());
        Self { window, state, bridge }
    }

    fn store(&self) -> FirstStartStore<'_> {
        self.window.global::<FirstStartStore>()
    }

    fn wait(&self, what: &str, pred: impl Fn(&AppState) -> bool) {
        let start = Instant::now();
        loop {
            self.state.borrow_mut().drain_worker_events();
            self.bridge.sync();
            if pred(&self.state.borrow()) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn preview(&self) {
        self.store().invoke_preview();
        self.wait("the preview", |s| {
            !s.first_start.waiting && (s.first_start.plan.is_empty() || !s.first_start.now.is_empty())
        });
    }

    /// Tweak ids with a change in effect, from the undo history.
    fn changed(&self) -> Vec<String> {
        let ledger = StateLedger::new(&self.state.borrow().ledger_path).unwrap();
        let mut ids: Vec<String> = ledger.get_history().unwrap().into_iter().map(|e| e.tweak_id).collect();
        ids.sort();
        ids.dedup();
        ids
    }
}

#[test]
fn a_known_user_sees_no_questions() {
    let h = Harness::start(&UserSettings { first_start_done: true, ..Default::default() });
    assert_eq!(h.store().get_step(), 0);
    assert_eq!(h.state.borrow().first_start.step, Step::Closed);
}

#[test]
fn nothing_changes_before_apply_and_skip_ends_it() {
    let h = Harness::start(&UserSettings::default());
    let st = h.store();
    assert_eq!(st.get_step(), 1, "the questions are open on the first start");
    st.invoke_set_usage(0);
    st.invoke_set_care(1);
    st.invoke_set_autostart(true);
    h.preview();
    assert_eq!(st.get_step(), 2);
    let planned = h.state.borrow().first_start.plan.len();
    assert!(planned > 0, "the gaming preset has something to change");
    assert_eq!(st.get_count() as usize, planned);
    let rows: Vec<_> = st.get_rows().iter().collect();
    assert!(rows.len() > planned, "a row per action, and one for the start at sign-in");
    // Every action row says what Windows has now.
    assert!(rows[1..].iter().all(|r| !r.now.is_empty() && !r.header.is_empty()));
    assert!(h.changed().is_empty(), "nothing is changed by looking");

    st.invoke_back();
    h.bridge.sync();
    assert_eq!(st.get_step(), 1);
    assert_eq!(st.get_usage(), 0, "the answers stay");
    st.invoke_skip();
    h.bridge.sync();
    assert_eq!(st.get_step(), 0);
    assert!(h.state.borrow().first_start.done, "saved with the settings, so it does not come back");
    assert!(!h.state.borrow().is_running_automation);
    assert!(h.changed().is_empty());
}

#[test]
fn apply_changes_exactly_the_previewed_tweaks() {
    let h = Harness::start(&UserSettings::default());
    let st = h.store();
    st.invoke_set_usage(1);
    h.preview();
    let mut plan = h.state.borrow().first_start.plan.clone();
    assert!(!plan.is_empty());
    st.invoke_apply();
    h.wait("the changes", |s| !s.is_running_automation);
    assert_eq!(st.get_step(), 0);
    assert!(h.state.borrow().first_start.done);
    plan.sort();
    assert_eq!(h.changed(), plan);
}

#[test]
fn careful_takes_only_safe_tweaks_and_never_more_than_balanced() {
    let h = Harness::start(&UserSettings::default());
    let st = h.store();
    for usage in 0..Usage::ALL.len() as i32 {
        let mut plans = Vec::new();
        for care in 0..Care::ALL.len() as i32 {
            st.invoke_set_usage(usage);
            st.invoke_set_care(care);
            h.preview();
            plans.push(h.state.borrow().first_start.plan.clone());
            st.invoke_back();
        }
        assert!(plans[0].iter().all(|id| plans[1].contains(id)), "usage {usage}");
        let s = h.state.borrow();
        for id in &plans[0] {
            let t = s.tweaks.iter().find(|t| &t.id == id).unwrap();
            assert_eq!(t.valuation.stability_risk, RiskLevel::Safe, "{id}");
            assert!(t.valuation.broken_features.is_empty() && !t.is_expert(), "{id}");
        }
    }
}
