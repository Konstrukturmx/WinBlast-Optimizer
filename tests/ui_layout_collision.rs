//! Responsive layout / collision sweep (headless, sandboxed backend — never touches the host).
//!
//! Renders every view at phone-narrow, tablet, laptop and desktop widths and checks, using the
//! element geometry from Slint's testing backend, that
//!   * no visible text runs off the right edge of the window, and
//!   * no two visible texts overlap each other inside the same region (shell or content viewport).
//!
//! It also checks that every ActiveView is reachable: routed in main.slint, a tab of
//! a page in the sidebar, and found by the search (Ctrl+K).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, LogicalSize};
use winblast0::app::{ActiveView, AppState};
use winblast0::backend::SandboxEnv;
use winblast0::core::risk::load_embedded_rules;
use winblast0::ui_slint::bridge::SlintBridge;
use winblast0::ui_slint::{AppStore, MainWindow};

const WIDTHS: [f32; 5] = [560.0, 800.0, 1024.0, 1366.0, 1920.0];
const HEIGHT: f32 = 820.0;

struct Harness {
    window: MainWindow,
    state: Rc<RefCell<AppState>>,
    bridge: Rc<SlintBridge>,
}

fn harness() -> Harness {
    i_slint_backend_testing::init_no_event_loop();
    let sbx = Arc::new(SandboxEnv::new());
    sbx.seed_all_tweaks(&load_embedded_rules());
    let mut st = AppState::new_with_backend(sbx);
    st.start_scan();
    let start = Instant::now();
    loop {
        st.drain_worker_events();
        if !st.is_scanning && !st.scan_results.is_empty() {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "sandbox scan timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
    st.progress_message = None;
    let window = MainWindow::new().expect("MainWindow");
    let state = Rc::new(RefCell::new(st));
    let bridge = SlintBridge::new_ephemeral(window.clone_strong(), state.clone());
    Harness { window, state, bridge }
}

#[derive(Clone, Debug)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: String,
}

impl Rect {
    fn of(e: &ElementHandle) -> Self {
        let p = e.absolute_position();
        let s = e.size();
        Rect { x: p.x, y: p.y, w: s.width, h: s.height, label: e.accessible_label().map(|l| l.to_string()).unwrap_or_default() }
    }
    fn right(&self) -> f32 {
        self.x + self.w
    }
    fn bottom(&self) -> f32 {
        self.y + self.h
    }
    fn inside(&self, top: f32, bottom: f32, width: f32) -> bool {
        self.y >= top - 0.5 && self.bottom() <= bottom + 0.5 && self.x >= -0.5 && self.right() <= width + 0.5
    }
    /// Overlap area that is clearly visible (both overlap extents above 3 px).
    fn overlap(&self, o: &Rect) -> Option<(f32, f32)> {
        let ox = self.right().min(o.right()) - self.x.max(o.x);
        let oy = self.bottom().min(o.bottom()) - self.y.max(o.y);
        (ox > 3.0 && oy > 3.0).then_some((ox, oy))
    }
}

fn region(window: &MainWindow, type_name: &str) -> Option<Rect> {
    ElementHandle::find_by_element_type_name(window, type_name).next().map(|e| Rect::of(&e))
}

fn is_text(e: &ElementHandle) -> bool {
    matches!(e.type_name().as_deref(), Some("Text") | Some("SimpleText"))
        && e.accessible_role() == Some(AccessibleRole::Text)
        && e.computed_opacity() > 0.05
}

fn key(r: &Rect) -> (i64, i64, i64, i64, String) {
    (r.x.round() as i64, r.y.round() as i64, r.w.round() as i64, r.h.round() as i64, r.label.clone())
}

/// Visible texts, each clipped to the viewport of the innermost scroll area (Flickable) that
/// contains it, so content scrolled out of view never counts as a collision.
fn visible_texts(window: &MainWindow) -> Vec<Rect> {
    use std::collections::HashMap;
    let mut clip: HashMap<(i64, i64, i64, i64, String), Rect> = HashMap::new();
    for f in ElementHandle::find_by_element_type_name(window, "Flickable") {
        let vp = Rect::of(&f);
        let area = vp.w * vp.h;
        f.visit_descendants(|e| {
            if is_text(&e) {
                let r = Rect::of(&e);
                let k = key(&r);
                let smaller = clip.get(&k).is_none_or(|c| c.w * c.h > area);
                if smaller {
                    clip.insert(k, vp.clone());
                }
            }
            std::ops::ControlFlow::<()>::Continue(())
        });
    }
    // Toasts float above the content on purpose; they are not layout collisions.
    let mut floating = std::collections::HashSet::new();
    for t in ElementHandle::find_by_element_type_name(window, "AppToasts") {
        t.visit_descendants(|e| {
            if is_text(&e) {
                floating.insert(key(&Rect::of(&e)));
            }
            std::ops::ControlFlow::<()>::Continue(())
        });
    }
    ElementHandle::find_by_element_type_name(window, "Text")
        .chain(ElementHandle::find_by_element_type_name(window, "SimpleText"))
        .filter(is_text)
        .map(|e| Rect::of(&e))
        .filter(|r| !floating.contains(&key(r)))
        .filter_map(|r| match clip.get(&key(&r)) {
            None => Some(r),
            Some(vp) => {
                let (x0, y0) = (r.x.max(vp.x), r.y.max(vp.y));
                let (x1, y1) = (r.right().min(vp.right()), r.bottom().min(vp.bottom()));
                (x1 - x0 > 0.5 && y1 - y0 > 0.5).then_some(Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0, label: r.label })
            }
        })
        .filter(|r| !r.label.trim().is_empty() && r.w > 0.5 && r.h > 0.5)
        .collect()
}

/// Let background work started by opening a view finish so the in-progress HUD is gone.
fn settle(h: &Harness) {
    let start = Instant::now();
    loop {
        h.state.borrow_mut().drain_worker_events();
        if h.state.borrow().busy_mask() == 0 || start.elapsed() > Duration::from_secs(5) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    if h.state.borrow().busy_mask() != 0 {
        h.state.borrow_mut().dismiss_progress_hud();
    }
    h.bridge.sync();
}

fn check_view(h: &Harness, view: ActiveView, width: f32) -> Vec<String> {
    h.window.window().set_size(LogicalSize::new(width, HEIGHT));
    h.window.global::<AppStore>().invoke_navigate(view.name().into());
    h.bridge.sync();
    settle(h);
    // Let entrance animations finish so positions are final.
    for _ in 0..30 {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
    }
    settle(h);

    let mut problems = Vec::new();
    let tag = format!("{}@{}px", view.name(), width);
    let top = region(&h.window, "AppTopBar").map(|r| r.bottom()).unwrap_or(0.0);
    let bottom = region(&h.window, "AppStatusBar").map_or(HEIGHT, |r| r.y);
    let texts = visible_texts(&h.window);

    for t in &texts {
        // Only texts that are on screen vertically (scrolled-away content is clipped).
        if t.bottom() <= 0.0 || t.y >= HEIGHT {
            continue;
        }
        if t.right() > width + 1.0 && t.x < width {
            problems.push(format!("{tag}: text '{}' runs off the right edge ({:.0} > {width})", t.label, t.right()));
        }
    }

    // Pairwise overlaps inside the shell bars or fully inside the content viewport.
    let in_content: Vec<&Rect> = texts.iter().filter(|t| t.inside(top, bottom, width)).collect();
    let in_shell: Vec<&Rect> = texts.iter().filter(|t| t.bottom() <= top + 0.5 && t.y >= -0.5).collect();
    for group in [in_content, in_shell] {
        for (i, a) in group.iter().enumerate() {
            for b in &group[i + 1..] {
                if let Some((ox, oy)) = a.overlap(b) {
                    problems.push(format!(
                        "{tag}: '{}' overlaps '{}' by {ox:.0}x{oy:.0}px at ({:.0},{:.0})",
                        a.label, b.label, a.x.max(b.x), a.y.max(b.y)
                    ));
                }
            }
        }
    }
    problems
}

#[test]
fn no_text_collisions_or_overflow_at_any_width() {
    let h = harness();
    let mut problems = Vec::new();
    for width in WIDTHS {
        for view in ActiveView::ALL_VIEWS {
            problems.extend(check_view(&h, view, width));
        }
    }
    // The longest translations (German, Russian) at a laptop-narrow width.
    let app = h.window.global::<AppStore>();
    for lang in [2, 5] {
        app.invoke_set_language(lang);
        h.bridge.sync();
        for view in ActiveView::ALL_VIEWS {
            problems.extend(check_view(&h, view, 800.0).into_iter().map(|p| format!("lang {lang}: {p}")));
        }
    }
    app.invoke_set_language(0);
    // Keep the state alive until the end (workers may still post events).
    h.state.borrow_mut().drain_worker_events();
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{} layout collisions:\n{}", problems.len(), problems.join("\n"));
}

/// The dialog of the first start: questions and preview, in every language.
#[test]
fn first_start_dialog_fits_in_every_language() {
    let h = harness();
    let app = h.window.global::<AppStore>();
    let mut problems = Vec::new();
    for lang in 0..8 {
        app.invoke_set_language(lang);
        for width in [560.0, 800.0, 1366.0] {
            h.window.window().set_size(LogicalSize::new(width, HEIGHT));
            for preview in [false, true] {
                {
                    let mut s = h.state.borrow_mut();
                    s.set_first_start_done(false);
                    s.first_start.autostart = true;
                    if preview {
                        s.first_start_preview();
                    }
                }
                settle(&h);
                let mut mine = std::collections::HashSet::new();
                for d in ElementHandle::find_by_element_type_name(&h.window, "FirstStartDialog") {
                    d.visit_descendants(|e| {
                        if is_text(&e) {
                            mine.insert(Rect::of(&e).label);
                        }
                        std::ops::ControlFlow::<()>::Continue(())
                    });
                }
                assert!(mine.len() > 5, "the dialog is shown");
                let card = region(&h.window, "FirstStartDialog").unwrap();
                // The page behind the dialog has its own checks: keep texts that are only in here.
                let texts: Vec<Rect> = visible_texts(&h.window).into_iter().filter(|t| mine.contains(&t.label)).collect();
                for (i, a) in texts.iter().enumerate() {
                    if a.right() > card.right() + 0.5 {
                        problems.push(format!("lang {lang}@{width} preview {preview}: '{}' runs off", a.label));
                    }
                    for b in &texts[i + 1..] {
                        if let Some((ox, oy)) = a.overlap(b) {
                            problems.push(format!("lang {lang}@{width} preview {preview}: '{}' overlaps '{}' by {ox:.0}x{oy:.0}", a.label, b.label));
                        }
                    }
                }
            }
        }
    }
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{} collisions:\n{}", problems.len(), problems.join("\n"));
}

/// The settings page with rows on every tab, an expanded row, an error and an import banner.
#[test]
fn windows_settings_tabs_fit_at_every_width() {
    use winblast0::ui_slint::WinTuneStore;
    let h = harness();
    for (sub, set) in [
        ("7516b95f-f776-4464-8c53-06167f40cc99", "3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e"),
        ("19cbb8fa-5279-450e-9fac-8a3d5fedd0c1", "12bbebe6-58d6-4636-95bb-3217ef867c1a"),
        ("2a737441-1930-4402-8d77-b2bebba308a3", "0853a681-27c8-4100-a2fd-82013e970683"),
    ] {
        let b = h.state.borrow().backend.clone();
        b.write_power_setting_index(None, sub, set, Some(50), Some(60), false).unwrap();
    }
    let st = h.window.global::<WinTuneStore>();
    let app = h.window.global::<AppStore>();
    let mut problems = Vec::new();
    for lang in [0, 2, 5] {
        app.invoke_set_language(lang);
        for width in WIDTHS {
            for tab in 0..6 {
                st.invoke_set_tab(tab);
                {
                    let mut s = h.state.borrow_mut();
                    s.wintune.expanded = Some("power_display_off".into());
                    s.wintune.errors.insert("power_usb_hub_timeout".into(), "1 < 2 < 3 < 4 ".repeat(8));
                }
                problems.extend(
                    check_view(&h, ActiveView::WinTune, width)
                        .into_iter()
                        .map(|p| format!("lang {lang} tab {tab}: {p}")),
                );
            }
        }
    }
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{} layout collisions:\n{}", problems.len(), problems.join("\n"));
}

#[test]
fn every_view_is_routed_listed_and_searchable() {
    use slint::Model;
    let main = include_str!("../ui/main.slint");
    let h = harness();
    let app = h.window.global::<AppStore>();
    let mut missing = Vec::new();
    for view in ActiveView::ALL_VIEWS {
        let n = view.name();
        if !main.contains(&format!("active-view == \"{n}\"")) {
            missing.push(format!("{n}: not routed in ui/main.slint"));
        }
        // Its page is in the sidebar, opens from there, and has a tab for the view.
        let page = view.page();
        if !app.get_pages().iter().any(|p| p.id == page.id()) {
            missing.push(format!("{n}: page {} is not in the sidebar", page.id()));
        }
        app.invoke_open_page(page.id().into());
        h.bridge.sync();
        assert_eq!(app.get_active_page(), page.id());
        if !app.get_page_tabs().iter().any(|t| t.view == n) {
            missing.push(format!("{n}: no tab on page {}", page.id()));
        }
        let name = winblast0::ui_slint::i18n::lookup(winblast0::core::i18n::Language::English, view.label_key());
        if !winblast0::ui_slint::palette::search(winblast0::core::i18n::Language::English, &name).iter().any(|i| i.id == n) {
            missing.push(format!("{n}: not found by the search"));
        }
    }
    assert!(missing.is_empty(), "unreachable pages:\n{}", missing.join("\n"));
}

#[test]
fn top_bar_fits_in_every_language_at_every_width() {
    let h = harness();
    let app = h.window.global::<AppStore>();
    let mut problems = Vec::new();
    for lang in 0..8 {
        app.invoke_set_language(lang);
        h.bridge.sync();
        for width in [560.0, 700.0, 800.0, 900.0, 1024.0, 1100.0, 1280.0, 1366.0, 1600.0, 1920.0] {
            problems.extend(
                check_view(&h, ActiveView::EasyDashboard, width)
                    .into_iter()
                    .filter(|p| p.contains("off the right edge") || overlap_y(p).is_some_and(|y| y < 44.0))
                    .map(|p| format!("lang {lang}: {p}")),
            );
        }
    }
    app.invoke_set_language(0);
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{} top bar collisions:\n{}", problems.len(), problems.join("\n"));
}

#[test]
fn top_bar_with_status_pill_fits_in_every_language_at_every_width() {
    let h = harness();
    let app = h.window.global::<AppStore>();
    let mut problems = Vec::new();
    for lang in 0..8 {
        app.invoke_set_language(lang);
        h.bridge.sync();
        for width in [560.0, 700.0, 800.0, 900.0, 1024.0, 1100.0, 1280.0, 1366.0, 1600.0, 1920.0] {
            h.window.window().set_size(LogicalSize::new(width, HEIGHT));
            app.set_hud_status(winblast0::core::extra_i18n::trf(
                winblast0::core::i18n::Language::ALL[lang as usize],
                "HudStatusScanning",
                &[],
            ).into());
            app.set_hud_elapsed("12s".into());
            app.set_hud_visible(true);
            for _ in 0..5 {
                i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
                slint::platform::update_timers_and_animations();
            }
            let top = region(&h.window, "AppTopBar").map(|r| r.bottom()).unwrap_or(44.0);
            let texts = visible_texts(&h.window);
            let in_shell: Vec<&Rect> = texts.iter().filter(|t| t.bottom() <= top + 0.5 && t.y >= -0.5).collect();
            for t in &in_shell {
                if t.right() > width + 1.0 && t.x < width {
                    problems.push(format!("lang {lang}@{width}px: '{}' runs off right edge ({:.0} > {width})", t.label, t.right()));
                }
            }
            for (i, a) in in_shell.iter().enumerate() {
                for b in &in_shell[i + 1..] {
                    if let Some((ox, oy)) = a.overlap(b) {
                        problems.push(format!(
                            "lang {lang}@{width}px: '{}' overlaps '{}' by {ox:.0}x{oy:.0}px at ({:.0},{:.0})",
                            a.label, b.label, a.x.max(b.x), a.y.max(b.y)
                        ));
                    }
                }
            }
        }
    }
    app.set_hud_visible(false);
    app.invoke_set_language(0);
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{} top bar (with status pill) collisions:\n{}", problems.len(), problems.join("\n"));
}

/// Y coordinate of an "... at (x,y)" overlap report.
fn overlap_y(p: &str) -> Option<f32> {
    let tail = &p[p.rfind(" at (")? + 5..];
    tail.trim_end_matches(')').split(',').nth(1)?.trim().parse().ok()
}

/// Small screens: the nav list scrolls with a scrollbar that is always shown while it overflows
/// (1.9.4). Fluent's own ScrollView bar only shows on hover, and the old list never grew taller
/// than its space, so pages below the fold could not be reached.
#[test]
fn sidebar_nav_list_scrolls_with_a_visible_scrollbar() {
    let sidebar = include_str!("../ui/shell/sidebar.slint");
    assert!(sidebar.contains("content-height: list.preferred-height"), "the list must report its full height");
    assert!(sidebar.contains("nav-overflows: list.preferred-height > nav-area.height"));
    assert!(sidebar.contains("if root.nav-overflows : track := Rectangle"), "scrollbar shown while the list overflows");
    assert!(sidebar.contains("changed pill-y =>"), "the active page is scrolled into view");
}
