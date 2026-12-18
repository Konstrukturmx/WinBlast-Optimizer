//! Hidden start, tray icon and Automatic while nobody sees the window, with the real event loop,
//! window and tray icon. Settings go to the sandbox backend, so nothing on this PC changes.
//!
//! Needs a desktop, so it only runs when asked: `cargo test --test tray_background -- --startup`
//! (`--startup` is what the start-up task passes: start hidden next to the clock).

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    if !std::env::args().any(|a| a == winblast0::core::autostart::STARTUP_ARG) {
        println!("tray_background: skipped (run with `-- --startup` on a desktop)");
        return;
    }
    // Debug builds of wgpu switch on the D3D12 debug layer, which ends the process at its first
    // message when a window is torn down. The shipped release build never has it.
    std::env::set_var("WGPU_VALIDATION", "0");
    std::env::set_var("WGPU_DEBUG", "0");
    desktop::run();
}

#[cfg(windows)]
mod desktop {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use slint::ComponentHandle;
    use winblast0::app::{ActiveView, AppState};
    use winblast0::backend::SandboxEnv;
    use winblast0::core::background;
    use winblast0::core::risk::load_embedded_rules;
    use winblast0::modes::thermal_modes::ThermalMode;
    use winblast0::ui_slint::bridge::SlintBridge;
    use winblast0::ui_slint::MainWindow;

    struct T {
        sbx: Arc<SandboxEnv>,
        state: Rc<RefCell<AppState>>,
        bridge: Rc<SlintBridge>,
        /// Where the window was before it went to the tray.
        placement: Cell<Option<background::Placement>>,
    }

    impl T {
        /// What Automatic reads next: CPU °C and graphics load %.
        fn probe(&self, temp: f32, gpu: f32) {
            self.sbx.inner.write().unwrap().auto_probe = (Some(temp), Some(gpu));
        }
        fn mode(&self) -> Option<ThermalMode> {
            self.state.try_borrow().ok().filter(|s| !s.thermal_busy).map(|s| s.thermal_mode)
        }
        /// The sandbox CPU is always busy with 18 to 43 %, so "idle" is Cool or Balanced here.
        fn calm(&self) -> bool {
            matches!(self.mode(), Some(ThermalMode::Cool | ThermalMode::Balanced))
        }
        fn hidden(&self) -> bool {
            !self.bridge.window().window().is_visible() && self.bridge.is_background()
        }
        /// Hidden, and the native window with its graphics device is gone.
        fn released(&self) -> bool {
            self.hidden() && background::app_window_count() == 0
        }
        fn shown(&self) -> bool {
            self.bridge.window().window().is_visible() && !self.bridge.is_background() && background::app_window_count() == 1
        }
        fn page(&self) -> Option<ActiveView> {
            self.state.try_borrow().ok().map(|s| s.active_view)
        }
    }

    /// (name, start action, done when)
    type Step = (&'static str, fn(&T), fn(&T) -> bool);

    const STEPS: &[Step] = &[
        ("hidden start: icon there, no window", |_| {}, |t| {
            t.bridge.tray_icon_seen() && background::tray_icon_registered() && t.released()
        }),
        (
            "hidden, light load: Automatic leaves the own settings, the icon shows the temperature",
            |t| {
                background::set_efficiency(true);
                t.probe(41.0, 1.0);
                t.state.borrow_mut().set_thermal_auto(true);
            },
            |t| t.released() && t.calm() && t.bridge.tray_tip().contains("CPU 41 °C"),
        ),
        ("hidden, game load: Automatic goes to Performance", |t| t.probe(58.0, 99.0), |t| {
            t.released() && t.mode() == Some(ThermalMode::Performance) && t.bridge.tray_tip().contains("CPU 58 °C")
        }),
        (
            "icon lost (Explorer restart): it comes back",
            |_| {
                assert!(background::drop_tray_icon_for_test(), "icon removed");
                assert!(!background::tray_icon_registered(), "Windows no longer has it");
            },
            |t| background::tray_icon_registered() && t.bridge.tray_icon_seen() && t.released(),
        ),
        ("opened again: the window is shown", |_| background::request_show(), |t| t.shown()),
        ("on the Sensors page", |t| t.state.borrow_mut().navigate(ActiveView::ThermalMonitor), |t| {
            t.shown() && t.page() == Some(ActiveView::ThermalMonitor) && background::window_placement().is_some()
        }),
        (
            "minimized: back to the tray, the window and its graphics device are gone",
            |t| {
                t.placement.set(background::window_placement());
                t.bridge.window().window().set_minimized(true)
            },
            |t| t.released(),
        ),
        ("minimized, light load: Automatic steps down", |t| t.probe(43.0, 1.0), |t| {
            t.released() && t.calm() && t.bridge.tray_tip().contains("CPU 43 °C")
        }),
        (
            "opened from the tray: a new window at the old place, on the same page",
            |t| t.bridge.show_window(),
            |t| {
                t.shown()
                    && t.page() == Some(ActiveView::ThermalMonitor)
                    && t.placement.get().is_some()
                    && background::window_placement() == t.placement.get()
            },
        ),
        (
            "maximized, then closed with the X: in the tray again",
            |t| {
                t.bridge.window().window().set_maximized(true);
            },
            |t| t.shown() && background::window_placement().is_some_and(|p| p.maximized),
        ),
        (
            "closed with the X: in the tray again, the window is gone",
            |t| {
                t.placement.set(background::window_placement());
                t.bridge.window().window().dispatch_event(slint::platform::WindowEvent::CloseRequested);
            },
            |t| t.released() && background::tray_icon_registered(),
        ),
        ("opened again: maximized as it was", |_| background::request_show(), |t| {
            t.shown() && background::window_placement().is_some_and(|p| p.maximized) && background::window_placement() == t.placement.get()
        }),
    ];

    const LIMIT: Duration = Duration::from_secs(60);

    pub fn run() {
        let sbx = SandboxEnv::new();
        sbx.seed_all_tweaks(&load_embedded_rules());
        let sbx = Arc::new(sbx);
        let mut state = AppState::new_with_backend(sbx.clone());
        state.setup_slint();
        let window = MainWindow::new().expect("window");
        let state = Rc::new(RefCell::new(state));
        let bridge = SlintBridge::new_ephemeral(window, state.clone());
        let t = Rc::new(T { sbx, state, bridge: bridge.clone(), placement: Cell::new(None) });

        let passed = Rc::new(Cell::new(0usize));
        let (step, done) = (Cell::new(None::<(usize, Instant)>), passed.clone());
        let timer = slint::Timer::default();
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(200), move || {
            let i = done.get();
            let Some((name, start, ok)) = STEPS.get(i) else { return };
            if step.get().is_none_or(|(n, _)| n != i) {
                start(&t);
                step.set(Some((i, Instant::now())));
                return;
            }
            let since = step.get().unwrap().1.elapsed();
            if ok(&t) {
                println!("ok   {:>5.1} s  {name}  [{}]", since.as_secs_f32(), t.bridge.tray_tip());
                done.set(i + 1);
                if i + 1 == STEPS.len() {
                    let _ = slint::quit_event_loop();
                }
            } else if since > LIMIT {
                println!(
                    "FAIL {name}: mode {:?}, hidden {}, icon {}, tip {}",
                    t.mode(),
                    t.hidden(),
                    background::tray_icon_registered(),
                    t.bridge.tray_tip()
                );
                let _ = slint::quit_event_loop();
            }
        });
        let r = bridge.run();
        eprintln!("event loop ended: {r:?}");
        r.expect("event loop");
        // The real sensors of this PC, read the way Automatic reads them in the tray.
        let _ = winblast0::hardware::thermal::read_gpu_load();
        std::thread::sleep(Duration::from_millis(600));
        println!(
            "this PC: CPU {:?} °C, GPU load {:?} %",
            winblast0::hardware::thermal::read_cpu_temp(),
            winblast0::hardware::thermal::read_gpu_load()
        );
        assert_eq!(passed.get(), STEPS.len(), "steps passed");
        println!("tray_background: all {} steps passed", STEPS.len());
    }
}
