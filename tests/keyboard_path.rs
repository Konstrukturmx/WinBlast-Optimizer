//! The main path with the keyboard alone (2.0 M4): scan, choose, preview, apply, undo. Tab reaches
//! every step, the focused control shows its ring and has a name for screen readers, and Space or
//! Enter works it. Headless, sandboxed backend.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalSize, SharedString};
use winblast0::app::{ActiveView, AppState};
use winblast0::backend::SandboxEnv;
use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::risk::load_embedded_rules;
use winblast0::ui_slint::bridge::SlintBridge;
use winblast0::ui_slint::{AppStore, MainWindow, MatrixStore};

/// The focus rings; each exists only while its control has the focus.
const RINGS: [&str; 5] = [
    "WbButton::focus-ring",
    "WbChip::focus-ring",
    "WbToggle::focus-ring",
    "WbSwitch::focus-ring",
    "NavButton::focus-ring",
];

struct Harness {
    window: MainWindow,
    state: Rc<RefCell<AppState>>,
    bridge: Rc<SlintBridge>,
}

impl Harness {
    fn new() -> Self {
        i_slint_backend_testing::init_no_event_loop();
        let sbx = Arc::new(SandboxEnv::new());
        sbx.seed_all_tweaks(&load_embedded_rules());
        let window = MainWindow::new().expect("MainWindow");
        let state = Rc::new(RefCell::new(AppState::new_with_backend(sbx)));
        let bridge = SlintBridge::new_ephemeral(window.clone_strong(), state.clone());
        window.window().set_size(LogicalSize::new(1366.0, 900.0));
        window.window().dispatch_event(WindowEvent::WindowActiveChanged(true));
        // The program scans by itself when it starts.
        let h = Self { window, state, bridge };
        h.state.borrow_mut().start_scan();
        h.wait("the first scan", |s| !s.is_scanning && !s.scan_results.is_empty());
        h
    }

    fn press(&self, key: impl Into<SharedString>) {
        let text = key.into();
        self.window.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        self.window.window().dispatch_event(WindowEvent::KeyReleased { text });
        self.bridge.sync();
    }

    fn wait(&self, what: &str, pred: impl Fn(&AppState) -> bool) {
        let start = Instant::now();
        loop {
            self.state.borrow_mut().drain_worker_events();
            self.bridge.sync();
            if pred(&self.state.borrow()) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(30), "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Screen-reader name of the control with the focus ring.
    fn focused(&self) -> Option<String> {
        let ring = RINGS.iter().find_map(|id| ElementHandle::find_by_element_id(&self.window, id).next())?;
        let center = |e: &ElementHandle| {
            let (p, s) = (e.absolute_position(), e.size());
            (p.x + s.width / 2.0, p.y + s.height / 2.0, s.width)
        };
        let r = center(&ring);
        let mut name = None;
        self.window_elements(|e| {
            if e.accessible_role().is_none() {
                return;
            }
            let c = center(e);
            if (c.0 - r.0).abs() < 1.0 && (c.1 - r.1).abs() < 1.0 && (c.2 - r.2).abs() < 5.0 {
                if let Some(l) = e.accessible_label().filter(|l| !l.is_empty()) {
                    name.get_or_insert(l.to_string());
                }
            }
        });
        Some(name.unwrap_or_else(|| panic!("a focused control without a name at {r:?}")))
    }

    fn window_elements(&self, mut f: impl FnMut(&ElementHandle)) {
        for type_name in ["WbButton", "WbChip", "WbCheckChip", "WbToggle", "WbSwitch", "NavButton"] {
            for e in ElementHandle::find_by_element_type_name(&self.window, type_name) {
                f(&e);
            }
        }
    }

    /// Press Tab until a control whose name passes has the focus.
    fn tab_to(&self, what: &str, pred: impl Fn(&str) -> bool) {
        let mut seen = Vec::new();
        for _ in 0..150 {
            self.press(Key::Tab);
            if let Some(name) = self.focused() {
                if pred(&name) {
                    return;
                }
                seen.push(name);
            }
        }
        panic!("Tab never reached {what}; it went through {seen:#?}");
    }

    fn active_changes(&self) -> usize {
        StateLedger::new(&self.state.borrow().ledger_path).unwrap().count_active().unwrap()
    }
}

#[test]
fn scan_preview_apply_and_undo_with_the_keyboard() {
    let h = Harness::new();
    let app = h.window.global::<AppStore>();
    h.tab_to("Scan System", |n| n == "Scan System");
    h.press(" ");
    assert!(h.state.borrow().is_scanning, "Space starts the scan");
    h.wait("the scan", |s| !s.is_scanning);

    h.tab_to("the Tweaks page", |n| n == "Tweaks");
    h.press(Key::Return);
    assert_eq!(h.state.borrow().active_view, ActiveView::AdvancedMatrix);

    // One tweak in the list; its switch carries the tweak's title.
    h.window.global::<MatrixStore>().invoke_query_edited("advertising".into());
    h.bridge.sync();
    let title = "Disable Advertising ID";
    h.tab_to(title, |n| n == title);
    h.press(" ");
    assert_eq!(h.window.global::<MatrixStore>().get_selected_count(), 1, "Space ticks the tweak");
    assert_eq!(h.active_changes(), 0, "choosing changes nothing");

    h.tab_to("Preview Diff", |n| n == "Preview Diff");
    h.press(Key::Return);
    assert!(app.get_diff_visible());
    h.press(Key::Escape);
    assert!(!app.get_diff_visible(), "Esc closes the preview");

    h.tab_to("Apply Selected", |n| n.starts_with("Apply Selected"));
    h.press(" ");
    h.wait("the change", |s| !s.is_applying && s.busy_mask() == 0);
    assert!(h.active_changes() > 0, "applied through the undo history");
    if app.get_diff_visible() {
        h.press(Key::Escape);
    }

    h.tab_to("the History page", |n| n == "History");
    h.press(Key::Return);
    h.wait("the history", |s| s.active_view == ActiveView::BackupCenter && s.busy_mask() == 0);
    while h.active_changes() > 0 {
        let before = h.active_changes();
        h.tab_to("an undo button", |n| n == "↩ Undo");
        h.press(" ");
        h.wait("the undo with the keyboard", |s| s.busy_mask() == 0 && h.active_changes() < before);
    }
}

/// Screen readers use the default action instead of keys.
#[test]
fn buttons_answer_the_default_action_of_screen_readers() {
    let h = Harness::new();
    let scan = ElementHandle::find_by_accessible_label(&h.window, "Scan System")
        .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button))
        .expect("a button named Scan System");
    scan.invoke_accessible_default_action();
    assert!(h.state.borrow().is_scanning);
    h.wait("the scan", |s| !s.is_scanning);
}
