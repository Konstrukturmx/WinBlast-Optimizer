//! `take_snapshot` of the real window shows the page that is open now, not the first snapshot
//! again (the documentation screenshot tour depends on it). Uses the sandbox backend, so nothing
//! on this PC changes.
//!
//! Needs a desktop, so it only runs when asked: `cargo test --test window_snapshot -- --desktop`
//! (add `WINBLAST_RENDERER=software` to check the software renderer).

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    if !std::env::args().any(|a| a == "--desktop") {
        println!("window_snapshot: skipped (run with `-- --desktop` on a desktop)");
        return;
    }
    std::env::set_var("WGPU_VALIDATION", "0");
    std::env::set_var("WGPU_DEBUG", "0");
    desktop::run();
}

#[cfg(windows)]
mod desktop {
    use std::cell::{Cell, RefCell};
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use slint::ComponentHandle;
    use winblast0::app::{ActiveView, AppState};
    use winblast0::core::backend::SandboxEnv;
    use winblast0::core::risk::load_embedded_rules;
    use winblast0::ui_slint::bridge::SlintBridge;
    use winblast0::ui_slint::MainWindow;

    const PAGES: [ActiveView; 3] = [ActiveView::AdvancedMatrix, ActiveView::Settings, ActiveView::HardwareView];

    pub fn run() {
        if std::env::var("WINBLAST_RENDERER").is_ok_and(|v| v.contains("software")) {
            winblast0::ui_slint::renderer::select_software().expect("software renderer");
        }
        let sbx = SandboxEnv::new();
        sbx.seed_all_tweaks(&load_embedded_rules());
        let mut state = AppState::new_with_backend(Arc::new(sbx));
        state.setup_slint();
        let state = Rc::new(RefCell::new(state));
        let window = MainWindow::new().expect("window");
        // As the real start: maximized, with the first-frame watcher (a rendering notifier).
        window.window().set_maximized(true);
        window.window().set_rendering_notifier(|_, _| {}).expect("rendering notifier");
        let bridge = SlintBridge::new_ephemeral(window, state.clone());
        // The real start also has the tray icon, a Slint component of its own.
        let _tray = winblast0::ui_slint::AppTray::new().expect("tray icon");

        let hashes = Rc::new(RefCell::new(Vec::<(ActiveView, u64)>::new()));
        let tick = Cell::new(0u32);
        let (b, h) = (bridge.clone(), hashes.clone());
        let timer = slint::Timer::default();
        // Every 500 ms: show, then per page navigate (tick 0), snapshot (tick 4).
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(500), move || {
            let n = tick.get();
            tick.set(n + 1);
            if n == 0 {
                b.window().show().expect("show");
                return;
            }
            let (page, step) = (((n - 1) / 6) as usize, (n - 1) % 6);
            let Some(view) = PAGES.get(page) else {
                let _ = slint::quit_event_loop();
                return;
            };
            match step {
                0 => {
                    state.borrow_mut().navigate(*view);
                    b.ctx().dirty.set(true);
                }
                5 => {
                    let shot = b.window().window().take_snapshot().expect("snapshot");
                    let mut hasher = DefaultHasher::new();
                    shot.as_bytes().hash(&mut hasher);
                    println!("{:?}: {}x{} hash {:016x}", view, shot.width(), shot.height(), hasher.finish());
                    h.borrow_mut().push((*view, hasher.finish()));
                }
                _ => {}
            }
        });
        bridge.run().expect("event loop");
        let hashes = hashes.borrow();
        assert_eq!(hashes.len(), PAGES.len(), "one snapshot per page");
        for (i, a) in hashes.iter().enumerate() {
            for b in &hashes[i + 1..] {
                assert_ne!(a.1, b.1, "{:?} and {:?} gave the same picture", a.0, b.0);
            }
        }
        println!("window_snapshot: {} pages, {} different pictures", PAGES.len(), PAGES.len());
    }
}
