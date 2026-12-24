//! Fan speeds, instant fan modes, Automatic following the system load, and the background mode.
//! Everything runs on the sandbox backend and never touches the host.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model};
use winblast0::app::{run_thermal_mode, ActiveView, AppState, WorkerEvent};
use winblast0::backend::{SandboxEnv, SystemBackend};
use winblast0::executor::live_effect::label_key;
use winblast0::core::risk::load_embedded_rules;
use winblast0::hardware::clocks::{Clocks, GpuClock, GpuClockSource};
use winblast0::hardware::fans::{FanKind, FanReading};
use winblast0::hardware::parking::SUB_PROCESSOR;
use winblast0::hardware::thermal::SystemThermalSnapshot;
use winblast0::modes::thermal_modes::{StepStatus, ThermalMode, PROCTHROTTLEMAX};
use winblast0::ui_slint::bridge::SlintBridge;
use winblast0::ui_slint::{AppStore, MainWindow, ThermalModeStore, ThermalStore};

fn app() -> (Arc<SandboxEnv>, AppState) {
    let sbx = SandboxEnv::new();
    sbx.seed_all_tweaks(&load_embedded_rules());
    let scheme = sbx.get_active_power_scheme().unwrap();
    sbx.write_power_setting_index(Some(&scheme), SUB_PROCESSOR, PROCTHROTTLEMAX, Some(95), Some(90), false).unwrap();
    let sbx = Arc::new(sbx);
    let state = AppState::new_with_backend(sbx.clone());
    (sbx, state)
}

fn wait(s: &mut AppState, what: &str, ok: impl Fn(&AppState) -> bool) {
    let start = Instant::now();
    while !ok(s) {
        s.poll_headless();
        assert!(start.elapsed() < Duration::from_secs(20), "{what}: {}", s.status_message);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn send_load(s: &mut AppState, cpu: f32, gpu: Option<f32>) {
    send_clocks(s, cpu, gpu, Clocks::default());
}

fn send_clocks(s: &mut AppState, cpu: f32, gpu: Option<f32>, clocks: Clocks) {
    let clocks = Box::new(clocks);
    s.tx_events.send(WorkerEvent::ThermalAutoSample { cpu, temp: None, gpu, clocks }).unwrap();
    s.drain_worker_events();
}

fn gpu_clock(mhz: f32, throttled: Option<bool>) -> Clocks {
    Clocks {
        cpu: None,
        gpu: Some(GpuClock {
            name: "Test GPU".into(),
            mhz,
            max_mhz: Some(2800.0),
            throttled,
            source: GpuClockSource::NvidiaDriver,
        }),
    }
}

fn max_state(sbx: &SandboxEnv) -> u32 {
    let scheme = sbx.get_active_power_scheme().unwrap();
    sbx.read_power_setting_index(Some(&scheme), SUB_PROCESSOR, PROCTHROTTLEMAX).unwrap().0
}

#[test]
fn a_mode_reaches_the_system_without_restart_steps() {
    let (sbx, mut s) = app();
    let before = max_state(&sbx);
    s.select_thermal_mode(ThermalMode::Silent);
    wait(&mut s, "silent", |s| !s.thermal_busy && s.thermal_mode == ThermalMode::Silent);
    assert_eq!(max_state(&sbx), 85);
    s.select_thermal_mode(ThermalMode::Default);
    wait(&mut s, "balanced", |s| !s.thermal_busy && s.thermal_mode == ThermalMode::Default);
    assert_eq!(max_state(&sbx), before);
}

#[test]
fn cooling_modes_skip_and_label_tweaks_that_would_need_a_restart() {
    let (sbx, s) = app();
    let tweaks = load_embedded_rules();
    let applied: Vec<String> = tweaks.iter().map(|t| t.id.clone()).collect();
    let out = run_thermal_mode(sbx.as_ref(), &s.ledger_path, &tweaks, ThermalMode::Silent, true, &applied, &[]);
    let mut skipped = 0;
    for step in &out.steps {
        let Some(id) = step.what.strip_prefix("tweak:") else { continue };
        match label_key(id) {
            Some(label) => {
                skipped += 1;
                assert_eq!(step.status, StepStatus::NeedsRestart(label), "{id}");
            }
            None => assert!(!matches!(step.status, StepStatus::NeedsRestart(_)), "{id}"),
        }
    }
    assert!(skipped >= 5, "the catalog has hot tweaks that need a restart: {skipped}");
    assert!(out.reverted.iter().all(|id| label_key(id).is_none()));
}

#[test]
fn a_click_during_a_change_is_not_lost() {
    let (sbx, mut s) = app();
    s.select_thermal_mode(ThermalMode::Cool);
    assert!(s.thermal_busy);
    s.select_thermal_mode(ThermalMode::Max);
    s.select_thermal_mode(ThermalMode::Silent);
    assert_eq!(s.thermal_pending, Some(ThermalMode::Silent), "the last click counts");
    wait(&mut s, "queued mode", |s| !s.thermal_busy && s.thermal_pending.is_none());
    assert_eq!(s.thermal_mode, ThermalMode::Silent);
    assert_eq!(max_state(&sbx), 85);
}

#[test]
fn automatic_applies_the_first_reading_and_follows_cpu_and_gpu() {
    let (sbx, mut s) = app();
    s.set_thermal_auto(true);
    send_load(&mut s, 3.0, Some(1.0));
    wait(&mut s, "idle", |s| !s.thermal_busy && s.thermal_mode == ThermalMode::Silent);
    assert_eq!(max_state(&sbx), 85);
    // A game: little CPU load, full graphics load. Two readings a second apart are enough.
    let start = Instant::now();
    while s.thermal_mode != ThermalMode::Performance {
        send_load(&mut s, 20.0, Some(98.0));
        s.poll_headless();
        assert!(start.elapsed() < Duration::from_secs(5), "{:?}", s.thermal_mode);
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(start.elapsed() < Duration::from_secs(4));
    wait(&mut s, "done", |s| !s.thermal_busy);
    assert_eq!(max_state(&sbx), 100);
    // A click on a mode ends Automatic at once.
    s.select_thermal_mode(ThermalMode::Cool);
    assert!(!s.thermal_auto);
    wait(&mut s, "cool", |s| !s.thermal_busy && s.thermal_mode == ThermalMode::Cool);
    send_load(&mut s, 100.0, Some(100.0));
    assert!(!s.thermal_busy, "late readings are ignored");
}

#[test]
fn automatic_counts_a_high_graphics_clock_as_load() {
    let (_sbx, mut s) = app();
    s.set_thermal_auto(true);
    send_load(&mut s, 3.0, Some(1.0));
    wait(&mut s, "idle", |s| !s.thermal_busy && s.thermal_mode == ThermalMode::Silent);
    // A frame-capped game: 6 % CPU, 25 % graphics load (Cool by load alone), clock at the top.
    let start = Instant::now();
    while s.thermal_mode != ThermalMode::Performance {
        send_clocks(&mut s, 6.0, Some(25.0), gpu_clock(2790.0, Some(false)));
        s.poll_headless();
        // A hang guard only: the switch runs on a worker, which a loaded build machine can hold up.
        assert!(start.elapsed() < Duration::from_secs(30), "{:?} {:?}", s.thermal_mode, s.thermal_auto_clocks);
        std::thread::sleep(Duration::from_millis(100));
    }
    let (_, verdict) = s.thermal_auto_clocks.clone().expect("clocks are kept for the page");
    assert!(verdict.load_pct > 70.0 && !verdict.throttled(), "{verdict:?}");
}

#[test]
fn automatic_steps_cooler_when_the_graphics_driver_reports_throttling() {
    let (_sbx, mut s) = app();
    s.set_thermal_auto(true);
    let start = Instant::now();
    while s.thermal_mode != ThermalMode::Performance || s.thermal_busy {
        send_clocks(&mut s, 95.0, Some(95.0), gpu_clock(2700.0, Some(false)));
        s.poll_headless();
        // A hang guard only (see above).
        assert!(start.elapsed() < Duration::from_secs(30), "{:?}", s.thermal_mode);
        std::thread::sleep(Duration::from_millis(100));
    }
    // Still busy, but now the driver slows the card for heat: one mode cooler once the readings
    // settled and the heat interval passed, without waiting for the load to drop.
    let start = Instant::now();
    let mut since_switch = None;
    while s.thermal_mode == ThermalMode::Performance {
        // Time since the switch to Performance, taken just before the reading that starts the
        // next switch (a busy machine makes the wait above end late, so the test's own clock
        // would start too late). The new mode shows once that switch has finished.
        let before = s.thermal_since_switch();
        send_clocks(&mut s, 95.0, Some(95.0), gpu_clock(2300.0, Some(true)));
        s.poll_headless();
        if since_switch.is_none() && s.thermal_since_switch() < before {
            since_switch = Some(before);
        }
        assert!(start.elapsed() < Duration::from_secs(20), "never stepped down: {:?}", s.thermal_auto_clocks);
        std::thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(s.thermal_mode, ThermalMode::Balanced);
    // Not before the readings settled since the switch (a fresh peak is needed first).
    let settle = Duration::from_secs_f32(winblast0::modes::thermal_modes::ClockWatch::SETTLE_S);
    let since_switch = since_switch.expect("the step down started a switch");
    assert!(since_switch + Duration::from_millis(250) >= settle, "stepped down {since_switch:?} after the switch");
}

#[test]
fn automatic_never_exceeds_the_limit_and_writes_no_new_ledger_rows() {
    let (_sbx, mut s) = app();
    s.set_thermal_auto(true);
    s.set_thermal_auto_ceiling(ThermalMode::Cool);
    let rows = |s: &AppState| {
        winblast0::backup::state_ledger::StateLedger::new(&s.ledger_path).unwrap().get_history().unwrap().len()
    };
    send_load(&mut s, 100.0, Some(100.0));
    wait(&mut s, "cool", |s| !s.thermal_busy && s.thermal_mode == ThermalMode::Cool);
    let first = rows(&s);
    for _ in 0..4 {
        s.set_thermal_auto(true);
        send_load(&mut s, 0.0, None);
        wait(&mut s, "silent", |s| !s.thermal_busy && s.thermal_mode == ThermalMode::Silent);
        s.set_thermal_auto(true);
        send_load(&mut s, 100.0, None);
        wait(&mut s, "cool", |s| !s.thermal_busy && s.thermal_mode == ThermalMode::Cool);
    }
    assert_eq!(rows(&s), first);
}

#[test]
fn the_monitor_rests_in_the_background_and_feeds_automatic() {
    let (sbx, mut s) = app();
    sbx.inner.write().unwrap().auto_probe = (Some(50.0), Some(40.0));
    s.set_telemetry_interval_ms(250);
    s.setup_slint();
    wait(&mut s, "metrics", |s| s.realtime_metrics.is_some());
    s.background = true;
    s.poll_headless();
    std::thread::sleep(Duration::from_millis(400));
    s.drain_worker_events();
    s.realtime_metrics = None;
    std::thread::sleep(Duration::from_millis(900));
    s.drain_worker_events();
    assert!(s.realtime_metrics.is_none(), "no readings while nobody looks");
    // Automatic keeps getting its readings there, and only those.
    s.set_thermal_auto(true);
    wait(&mut s, "auto reading", |s| s.thermal_auto_input.is_some());
    assert!(s.realtime_metrics.is_none());
    // Back in the foreground at once, not after the next long pause.
    s.set_thermal_auto(false);
    s.background = false;
    let start = Instant::now();
    wait(&mut s, "metrics again", |s| s.realtime_metrics.is_some());
    assert!(start.elapsed() < Duration::from_secs(3));
}

struct Ui {
    sbx: Arc<SandboxEnv>,
    window: MainWindow,
    state: Rc<RefCell<AppState>>,
    bridge: Rc<SlintBridge>,
}

fn ui() -> Ui {
    i_slint_backend_testing::init_no_event_loop();
    let (sbx, s) = app();
    let window = MainWindow::new().unwrap();
    let state = Rc::new(RefCell::new(s));
    let bridge = SlintBridge::new_ephemeral(window.clone_strong(), state.clone());
    Ui { sbx, window, state, bridge }
}

#[test]
fn fan_speeds_are_shown_with_the_modes_and_missing_ones_are_named() {
    let u = ui();
    u.window.global::<AppStore>().invoke_navigate(ActiveView::ThermalMonitor.name().into());
    let st = u.window.global::<ThermalStore>();
    let refresh = |fans: Vec<FanReading>| {
        u.sbx.inner.write().unwrap().thermal_snapshot = SystemThermalSnapshot { fans, ..Default::default() };
        st.invoke_refresh();
        wait(&mut u.state.borrow_mut(), "snapshot", |s| !s.is_thermal_scanning && s.thermal_snapshot.is_some());
        u.bridge.sync();
    };
    refresh(Vec::new());
    assert_eq!(st.get_fans().row_count(), 0);
    assert_eq!(st.get_gpu_fan_text(), "—");
    assert_eq!(st.get_chassis_fan_text(), "—");
    assert!(st.get_chassis_fan_detail().contains("LibreHardwareMonitor"));
    let fan = |kind, name: &str, rpm, pct| FanReading { kind, name: name.into(), rpm, pct, source: "Test".into() };
    refresh(vec![
        fan(FanKind::Gpu, "RTX", Some(0), Some(0)),
        fan(FanKind::Chassis, "Fan #1", Some(812), None),
        fan(FanKind::Chassis, "Fan #2", Some(640), None),
    ]);
    assert_eq!(st.get_gpu_fan_text(), "0 RPM (0%)", "a stopped fan is a reading, not a missing one");
    assert_eq!(st.get_chassis_fan_text(), "812 RPM");
    let rows: Vec<_> = st.get_fans().iter().collect();
    assert_eq!(rows.len(), 3);
    assert!(rows[2].name.contains("Fan #2") && rows[2].value == "640 RPM");
}

#[test]
fn clocks_are_shown_on_the_sensors_page_and_missing_ones_are_named() {
    use winblast0::hardware::clocks::CpuClock;
    let u = ui();
    u.window.global::<AppStore>().invoke_navigate(ActiveView::ThermalMonitor.name().into());
    let st = u.window.global::<ThermalStore>();
    let refresh = |clocks: Clocks| {
        u.sbx.inner.write().unwrap().thermal_snapshot = SystemThermalSnapshot { clocks, ..Default::default() };
        st.invoke_refresh();
        wait(&mut u.state.borrow_mut(), "snapshot", |s| !s.is_thermal_scanning && s.thermal_snapshot.is_some());
        u.bridge.sync();
    };
    refresh(Clocks::default());
    assert_eq!(st.get_cpu_clock_text(), "—");
    assert_eq!(st.get_gpu_clock_text(), "—");
    assert!(st.get_cpu_clock_detail().contains("Not reported"), "{}", st.get_cpu_clock_detail());
    let mut clocks = gpu_clock(2310.0, Some(true));
    clocks.cpu = Some(CpuClock { mhz: 4617.0, base_mhz: 3800.0, perf_pct: 121.5, limit_pct: Some(72.0) });
    refresh(clocks);
    assert_eq!(st.get_cpu_clock_text(), "4.62 GHz");
    let cpu = st.get_cpu_clock_detail();
    assert!(cpu.contains("3.80 GHz") && cpu.contains("122") && cpu.contains("72 %"), "{cpu}");
    assert_eq!(st.get_gpu_clock_text(), "2.31 GHz");
    let gpu = st.get_gpu_clock_detail();
    assert!(gpu.contains("Test GPU") && gpu.contains("2.80 GHz") && gpu.contains("heat") && gpu.contains("NVML"), "{gpu}");
}

#[test]
fn background_mode_draws_nothing_and_catches_up_when_shown() {
    let u = ui();
    u.bridge.tick();
    let modes = u.window.global::<ThermalModeStore>();
    u.window.global::<AppStore>().invoke_navigate(ActiveView::ThermalMonitor.name().into());
    u.bridge.tick();
    assert_eq!(modes.get_current(), ThermalMode::Default.index() as i32);
    u.bridge.set_background(true);
    assert!(u.bridge.is_background() && u.state.borrow().background);
    u.state.borrow_mut().select_thermal_mode(ThermalMode::Silent);
    let start = Instant::now();
    while u.state.borrow().thermal_mode != ThermalMode::Silent {
        u.bridge.tick();
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(modes.get_current(), ThermalMode::Default.index() as i32, "stores rest in the background");
    u.bridge.set_background(false);
    assert!(!u.state.borrow().background);
    assert_eq!(modes.get_current(), ThermalMode::Silent.index() as i32);
}

#[test]
fn tray_setting_is_off_by_default_and_remembered() {
    use winblast0::core::settings::UserSettings;
    assert!(!UserSettings::default().tray);
    assert!(UserSettings::from_json_bytes(br#"{"tray": true}"#).tray);
    let u = ui();
    let store = u.window.global::<AppStore>();
    assert!(!store.get_tray());
    store.invoke_toggle_tray();
    u.bridge.tick();
    assert!(store.get_tray());
    store.invoke_toggle_tray();
    u.bridge.tick();
    assert!(!store.get_tray());
}

#[test]
fn every_new_text_exists_in_all_languages() {
    use winblast0::core::extra_i18n::tr_extra;
    use winblast0::core::i18n::Language;
    for key in [
        "FanGpu", "FanChassis", "FanNoGpu", "FanNoChassis", "FanNone", "StepSkipped", "ThermalQueued", "LeverGpuFan",
        "LeverGpuFanTip", "TraySetting", "TraySettingDesc", "TrayOpen", "TrayExit", "PlanStaged",
        "ConfirmSuffix", "ChangelogClearTip", "AppxProtectedTip",
        "DriverWhqlSigned", "DriverUnverified", "DriverVerifyUpdate",
        "AutostartSetting", "AutostartSettingDesc", "AutostartFailed", "PingOffline", "DiskTrimUnknown", "AboutWhatsNew200", "AboutNew200a", "AboutNew200b", "AboutNew200c", "AboutWhatsNew181", "AboutNew181a", "AboutNew181b", "AboutNew181c",
    ] {
        for lang in Language::ALL {
            assert!(tr_extra(lang, key).is_some_and(|t| !t.trim().is_empty()), "{key} {lang:?}");
        }
    }
}
