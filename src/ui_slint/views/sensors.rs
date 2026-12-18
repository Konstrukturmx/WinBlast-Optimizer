//! CPU Core Parking, Thermal & Fan monitor and Disk Health binders.
//! No fabricated values: missing sensors render as "—" with the honest OEM banner.

use std::rc::Rc;

use slint::{ComponentHandle, SharedString, VecModel};

use crate::app::AppState;
use crate::core::i18n::TextKey;
use crate::core::view_i18n::ViewTextKey;
use crate::hardware::tbw::HostWrites;
use crate::hardware::clocks::format_mhz;
use crate::hardware::fans::FanKind;
use crate::hardware::thermal::ThermalHealth;

use super::super::ctx::Ctx;
use super::super::models::{new_model, sync_vec};
use super::super::{
    CoreCard, DiskStore, DriveCard, FanRow, MainWindow, ModeCard, ModeStep, ParkingStore, ThermalModeStore, ThermalRow,
    ThermalStore,
};
use crate::modes::thermal_modes::{AutoInput, Lever, StepStatus, ThermalMode};

const DASH: &str = "—";

/// Progress-bar fraction and label of a core's utilization; "—" and an empty bar when it was
/// not measured (never "0.0%").
fn core_usage_display(usage: Option<f32>) -> (f32, String) {
    match usage {
        Some(u) => ((u / 100.0).clamp(0.02, 1.0), format!("{u:.1}%")),
        None => (0.0, DASH.to_string()),
    }
}

pub fn temp_tone(t: f32, warn: f32, hot: f32) -> &'static str {
    if t > hot {
        "danger"
    } else if t > warn {
        "warning"
    } else {
        "success"
    }
}

pub struct SensorsView {
    cores: Rc<VecModel<CoreCard>>,
    thermals: Rc<VecModel<ThermalRow>>,
    drives: Rc<VecModel<DriveCard>>,
    modes: Rc<VecModel<ModeCard>>,
    fans: Rc<VecModel<FanRow>>,
    steps: Rc<VecModel<ModeStep>>,
}

impl SensorsView {
    pub fn new(window: &MainWindow) -> Self {
        let (cores, a) = new_model();
        let (thermals, b) = new_model();
        let (drives, c) = new_model();
        let (modes, m) = new_model();
        let (steps, n) = new_model();
        let (fans, f) = new_model();
        window.global::<ThermalStore>().set_fans(f);
        window.global::<ThermalModeStore>().set_modes(m);
        window.global::<ThermalModeStore>().set_steps(n);
        window.global::<ParkingStore>().set_cores(a);
        window.global::<ThermalStore>().set_components(b);
        window.global::<DiskStore>().set_drives(c);
        Self { cores, thermals, drives, modes, fans, steps }
    }

    pub fn bind(&self, window: &MainWindow, ctx: &Ctx) {
        let p = window.global::<ParkingStore>();
        let c = ctx.clone();
        p.on_unpark_all(move || {
            c.act(|s| s.unpark_all_cores());
        });
        let c = ctx.clone();
        p.on_restore_stock(move || {
            c.act(|s| s.restore_stock_parking());
        });
        let c = ctx.clone();
        p.on_refresh(move || {
            c.act(|s| s.refresh_core_parking());
        });
        let c = ctx.clone();
        window.global::<ThermalStore>().on_refresh(move || {
            c.act(|s| s.scan_thermal_snapshot_async());
        });
        let tm = window.global::<ThermalModeStore>();
        let c = ctx.clone();
        tm.on_select(move |i| {
            if let Some(m) = ThermalMode::from_index(i) {
                c.act(move |s| s.select_thermal_mode(m));
            }
        });
        let c = ctx.clone();
        tm.on_set_auto(move |on| {
            c.act(move |s| s.set_thermal_auto(on));
        });
        let c = ctx.clone();
        tm.on_set_ceiling(move |i| {
            if let Some(m) = ThermalMode::from_index(i) {
                c.act(move |s| s.set_thermal_auto_ceiling(m));
            }
        });
        let c = ctx.clone();
        tm.on_restore(move || {
            c.act(|s| s.restore_thermal_originals());
        });
        let c = ctx.clone();
        tm.on_calibrate(move || {
            c.act(|s| s.start_calibration());
        });
        let ts = window.global::<ThermalStore>();
        let c = ctx.clone();
        ts.on_pawnio_install(move || {
            c.act(|s| s.install_pawnio());
        });
        let c = ctx.clone();
        ts.on_pawnio_dismiss(move || {
            c.act(|s| s.dismiss_pawnio());
        });
        let c = ctx.clone();
        ts.on_restart_admin(move || {
            c.act(|s| s.relaunch_as_admin());
        });
        let d = window.global::<DiskStore>();
        let c = ctx.clone();
        d.on_refresh(move || {
            c.act(|s| s.scan_disk_health_async());
        });
        let c = ctx.clone();
        d.on_trim_all(move || {
            c.act(|s| s.run_trim_all_async());
        });
    }

    pub fn sync_parking(&self, window: &MainWindow, s: &AppState) {
        let st = window.global::<ParkingStore>();
        let cp = &s.core_parking;
        st.set_fully_unparked(cp.is_fully_unparked);
        st.set_total(cp.total_cores as i32);
        let parking_measured = cp.parking_measured();
        st.set_parking_measured(parking_measured);
        st.set_unparked(cp.unparked_count as i32);
        st.set_parked(cp.parked_count as i32);
        st.set_min_ac_dc(if cp.thresholds_known {
            format!("{}% / {}%", cp.min_cores_ac_pct, cp.min_cores_dc_pct).into()
        } else {
            DASH.into()
        });
        let plan = s
            .power_schemes
            .iter()
            .find(|p| p.is_active)
            .map(|p| p.friendly_name.clone())
            .unwrap_or_default();
        st.set_plan(plan.clone().into());
        let min_now = if cp.on_ac_power { cp.min_cores_ac_pct } else { cp.min_cores_dc_pct };
        let hint = if cp.total_cores == 0 || !cp.thresholds_known {
            String::new()
        } else if cp.is_fully_unparked {
            s.tr_x("ParkingHintAllAwake", &[if plan.is_empty() { "?" } else { plan.as_str() }])
        } else if parking_measured && cp.parked_count == 0 {
            s.tr_x("ParkingHintAllowed", &[&min_now.to_string()])
        } else {
            String::new()
        };
        st.set_hint(hint.into());
        let imp = crate::core::tweak_explain::impact("cpu_unpark_all");
        st.set_unpark_tip(crate::core::tweak_explain::text("cpu_unpark_all", s.language).unwrap_or("").into());
        st.set_unpark_heat(imp.heat as i32);
        st.set_unpark_fan(imp.fan as i32);
        st.set_unpark_speed(imp.speed as i32);
        st.set_inflight(s.core_parking_action_inflight || s.pending_parking_action.is_some());
        st.set_rolling_back(s.is_rolling_back);
        sync_vec(
            &self.cores,
            cp.cores
                .iter()
                .map(|c| {
                    let label = match c.core_type_label.as_str() {
                        "P-Core" => s.tr(TextKey::PCoreLabel),
                        "E-Core" => s.tr(TextKey::ECoreLabel),
                        _ => s.tr(TextKey::CoreLabel),
                    };
                    let (usage, usage_text) = core_usage_display(c.measured_usage());
                    CoreCard {
                        title: format!("{label} #{}", c.core_index).into(),
                        parked: parking_measured && c.is_parked,
                        parking_known: parking_measured,
                        usage,
                        usage_text: usage_text.into(),
                    }
                })
                .collect(),
        );
    }

    /// Cooling & fan modes card on the Thermal page.
    pub fn sync_thermal_modes(&self, window: &MainWindow, s: &AppState) {
        let st = window.global::<ThermalModeStore>();
        st.set_current(s.thermal_mode.index() as i32);
        st.set_auto(s.thermal_auto);
        st.set_ceiling(s.thermal_auto_ceiling.index() as i32);
        st.set_busy(s.thermal_busy);
        let mode_name = |m: ThermalMode| s.tr_x(&format!("ThermalMode{}", m.key()), &[]);
        st.set_guard(
            if s.thermal_auto {
                String::new()
            } else if let Some(base) = s.thermal_guard.base() {
                s.tr_x("ThermalGuardHolding", &[&mode_name(s.thermal_mode), &mode_name(base)])
            } else if let Some(t) = s.thermal_guard_temp {
                s.tr_x("ThermalGuardWatching", &[&format!("{t:.0}")])
            } else if s.thermal_snapshot.as_ref().is_some_and(|t| t.cpu_temp_source.is_empty()) {
                s.tr_x("ThermalGuardNoSensor", &[])
            } else {
                String::new()
            }
            .into(),
        );
        st.set_auto_input(
            match s.thermal_auto_input {
                Some(AutoInput::Temperature { cpu_c, load_pct }) => s.tr_x(
                    "ThermalAutoInputTemp",
                    &[&format!("{cpu_c:.0}"), &format!("{load_pct:.0}")],
                ),
                Some(AutoInput::Load { load_pct }) => {
                    s.tr_x("ThermalAutoInputLoad", &[&format!("{load_pct:.0}")])
                }
                None => s.tr_x("ThermalAutoWaiting", &[]),
            }
            .into(),
        );
        // What the clocks add to Automatic: their load, and a step cooler while throttled.
        st.set_auto_clocks(
            match &s.thermal_auto_clocks {
                Some((c, v)) => {
                    let cpu = c.cpu.map_or(DASH.to_string(), |c| format_mhz(c.mhz));
                    let gpu = c.gpu.as_ref().map_or(DASH.to_string(), |g| format_mhz(g.mhz));
                    let mut line = s.tr_x("ThermalAutoClocks", &[&cpu, &gpu, &format!("{:.0}", v.load_pct)]);
                    for (on, key) in [(v.cpu_throttled, "ThermalAutoThrottledCpu"), (v.gpu_throttled, "ThermalAutoThrottledGpu")] {
                        if on {
                            line.push(' ');
                            line.push_str(&s.tr_x(key, &[]));
                        }
                    }
                    line
                }
                None => String::new(),
            }
            .into(),
        );
        let card = |m: ThermalMode| ModeCard {
            index: m.index() as i32,
            name: s.tr_x(&format!("ThermalMode{}", m.key()), &[]).into(),
            tip: s.tr_x(&format!("ThermalMode{}Tip", m.key()), &[]).into(),
            active: m == s.thermal_mode,
        };
        st.set_default_mode(card(ThermalMode::Default));
        sync_vec(&self.modes, ThermalMode::ALL.iter().map(|m| card(*m)).collect());

        // This PC: what it is, and which controls it cannot use (and why).
        let p = crate::hardware::profile::HwProfile::get();
        st.set_hw_summary(p.summary().into());
        let missing: Vec<String> = s
            .thermal_caps
            .iter()
            .filter_map(|(l, c)| c.reason().map(|r| format!("{} ({})", s.tr_x(&format!("Lever{}", l.key()), &[]), s.tr_x(r, &[]))))
            .collect();
        st.set_caps_note(if missing.is_empty() { String::new() } else { s.tr_x("ThermalCapsNote", &[&missing.join(", ")]) }.into());

        // Calibrate: only with a real CPU sensor and a usable clock cap.
        let real_sensor = s.thermal_snapshot.as_ref().is_some_and(|t| {
            !t.cpu_temp_source.is_empty() && t.cpu_temp_source != crate::hardware::cpu_temp::CpuTempSource::AcpiZone.label()
        });
        let cap_ok = s
            .thermal_caps
            .iter()
            .any(|(l, c)| *l == crate::modes::thermal_modes::Lever::FreqCap && *c == crate::modes::thermal_modes::Capability::Works);
        st.set_can_calibrate(real_sensor && cap_ok);
        st.set_calibrating(s.calibrating);
        let mhz = |v: u32| format!("{:.1} GHz", v as f32 / 1000.0);
        st.set_calibrate_status(
            if let Some((i, n)) = s.calibrate_progress.filter(|_| s.calibrating) {
                s.tr_x("ThermalCalibrateRunning", &[&(i + 1).min(n).to_string(), &n.to_string()])
            } else {
                match (&s.calibrate_result, crate::modes::thermal_modes::calibration().filter(|c| crate::modes::thermal_modes::CalibrationFit::fits(c, p))) {
                    (Some(Err(e)), _) => s.tr_x("ThermalCalibrateFailed", &[e]),
                    (_, Some(c)) => s.tr_x("ThermalCalibrateDone", &[&mhz(c.cool), &mhz(c.balanced), &mhz(c.performance)]),
                    _ if cap_ok && !real_sensor && s.thermal_snapshot.is_some() => s.tr_x("ThermalCalibrateNeedsSensor", &[]),
                    _ => String::new(),
                }
            }
            .into(),
        );

        // PawnIO card (never in a VM; hidden after "Not now" until something fails).
        let ts = window.global::<ThermalStore>();
        use crate::hardware::pawnio_setup::Offer;
        let base = match s.pawnio_offer {
            Offer::Installed => "",
            Offer::Install => "install",
            Offer::Update => "update",
            Offer::NeedsAdmin => "admin",
        };
        let offer = match &s.pawnio_result {
            // Card stays up with the result until "Not now"/close.
            _ if s.pawnio_dismissed => "",
            Some(Ok(())) => "done",
            _ => base,
        };
        ts.set_pawnio_offer(offer.into());
        ts.set_pawnio_busy(s.pawnio_busy);
        ts.set_pawnio_status(
            if s.pawnio_busy {
                s.tr_x("PawnioInstalling", &[])
            } else {
                match &s.pawnio_result {
                    Some(Ok(())) => s.tr_x("PawnioInstalled", &[]),
                    Some(Err(e)) => s.tr_x("PawnioFailed", &[e]),
                    None => String::new(),
                }
            }
            .into(),
        );
        sync_vec(
            &self.steps,
            s.thermal_steps
                .iter()
                .map(|step| {
                    let (status, tone, detail) = match &step.status {
                        StepStatus::Applied if step.what.starts_with("tweak:") => {
                            (s.tr_x("StepTweakOff", &[]), "success", String::new())
                        }
                        StepStatus::Restored if step.what.starts_with("tweak:") => {
                            (s.tr_x("StepTweakOn", &[]), "success", String::new())
                        }
                        StepStatus::Applied => (s.tr_x("StepApplied", &[]), "success", String::new()),
                        StepStatus::Restored => (s.tr_x("StepRestored", &[]), "success", String::new()),
                        StepStatus::AlreadyOriginal => (s.tr_x("StepOriginal", &[]), "muted", String::new()),
                        StepStatus::Unsupported(why) => (s.tr_x("StepUnsupported", &[]), "muted", why.clone()),
                        StepStatus::NeedsRestart(label) => {
                            (s.tr_x("StepSkipped", &[]), "muted", s.tr_x(label, &[]))
                        }
                        StepStatus::Failed(why) => (s.tr_x("StepFailed", &[]), "danger", why.clone()),
                    };
                    let (name, tip, imp) = if let Some(id) = step.what.strip_prefix("tweak:") {
                        let title = s
                            .tweaks
                            .iter()
                            .find(|t| t.id == id)
                            .map(|t| s.tweak_title(id, &t.title).to_string())
                            .unwrap_or_else(|| id.to_string());
                        let i = crate::core::tweak_explain::impact(id);
                        (
                            title,
                            crate::core::tweak_explain::text(id, s.language).unwrap_or("").to_string(),
                            (i.heat, i.fan, i.speed),
                        )
                    } else {
                        let lever = Lever::ALL.iter().find(|l| l.key() == step.what);
                        let key = lever.map(|l| l.key()).unwrap_or("All");
                        (
                            s.tr_x(&format!("Lever{key}"), &[]),
                            lever.map(|_| s.tr_x(&format!("Lever{key}Tip"), &[])).unwrap_or_default(),
                            lever.map(|l| l.impact()).unwrap_or_default(),
                        )
                    };
                    ModeStep {
                        name: name.into(),
                        tip: tip.into(),
                        status: status.into(),
                        detail: detail.into(),
                        tone: tone.into(),
                        heat: imp.0 as i32,
                        fan: imp.1 as i32,
                        speed: imp.2 as i32,
                    }
                })
                .collect(),
        );
    }

    pub fn sync_thermal(&self, window: &MainWindow, s: &AppState) {
        self.sync_thermal_modes(window, s);
        let st = window.global::<ThermalStore>();
        st.set_scanning(s.is_thermal_scanning);
        let t = s.thermal_snapshot.clone().unwrap_or_default();
        let real = t.sensors_available;
        st.set_sensors_available(real);
        let fmt = |v: f32| if real && v.is_finite() && v > 0.0 { format!("{v:.1}°C") } else { DASH.to_string() };
        let throttle = |b: Option<bool>| match b {
            Some(true) => format!(" • {}", s.tr_v(ViewTextKey::ThermalThrottlingActive)),
            Some(false) => format!(" • {}", s.tr_v(ViewTextKey::ThermalThrottlingNone)),
            None => String::new(),
        };
        st.set_cpu_temp(fmt(t.cpu_package_temp_c).into());
        st.set_cpu_tone(if real && t.cpu_package_temp_c > 0.0 { temp_tone(t.cpu_package_temp_c, 75.0, 85.0) } else { "muted" }.into());
        st.set_cpu_detail(if real && t.cpu_package_temp_c > 0.0 {
            let mut d = s.tr_x("ThermalCpuSourceLine", &[&t.cpu_temp_source]);
            if t.cpu_max_core_temp_c > t.cpu_package_temp_c {
                d.push_str(&format!(" • {}: {}", s.tr_v(ViewTextKey::ThermalMaxCore), fmt(t.cpu_max_core_temp_c)));
            }
            d.push_str(&throttle(t.cpu_throttling_active));
            d.into()
        } else if !t.cpu_hint_key.is_empty() {
            s.tr_x(&t.cpu_hint_key, &[]).into()
        } else {
            SharedString::new()
        });
        st.set_gpu_temp(fmt(t.gpu_core_temp_c).into());
        st.set_gpu_tone(if real && t.gpu_core_temp_c > 0.0 { temp_tone(t.gpu_core_temp_c, 72.0, 83.0) } else { "muted" }.into());
        st.set_gpu_detail(if real && t.gpu_core_temp_c > 0.0 {
            format!("Hotspot: {}{}", fmt(t.gpu_hotspot_temp_c), throttle(t.gpu_throttling_active)).into()
        } else {
            SharedString::new()
        });
        // Clocks: shown whenever read (no sensor driver needed); a missing one is named.
        let loaded = s.thermal_snapshot.is_some();
        let none = if loaded { s.tr_x("ClockNone", &[]) } else { String::new() };
        match t.clocks.cpu {
            Some(c) => {
                st.set_cpu_clock_text(format_mhz(c.mhz).into());
                let mut d = s.tr_x("ClockCpuDetail", &[&format_mhz(c.base_mhz), &format!("{:.0}", c.perf_pct)]);
                if let Some(l) = c.limit_pct.filter(|l| *l < 100.0) {
                    d.push_str(&format!(" • {}", s.tr_x("ClockLimited", &[&format!("{l:.0}")])));
                }
                st.set_cpu_clock_detail(d.into());
            }
            None => {
                st.set_cpu_clock_text(DASH.into());
                st.set_cpu_clock_detail(none.clone().into());
            }
        }
        match &t.clocks.gpu {
            Some(g) => {
                st.set_gpu_clock_text(format_mhz(g.mhz).into());
                let mut d = g.name.clone();
                if let Some(m) = g.max_mhz {
                    d.push_str(&format!(" • {}", s.tr_x("ClockMax", &[&format_mhz(m)])));
                }
                if g.throttled == Some(true) {
                    d.push_str(&format!(" • {}", s.tr_x("ClockThrottled", &[])));
                }
                d.push_str(&format!(" • {}", g.source.label()));
                st.set_gpu_clock_detail(d.into());
            }
            None => {
                st.set_gpu_clock_text(DASH.into());
                st.set_gpu_clock_detail(none.into());
            }
        }
        // One line per fan; a missing source is named, never replaced by a number.
        let gauge = |kind: FanKind, none: &str| {
            let fans: Vec<_> = t.fans.iter().filter(|f| f.kind == kind).collect();
            let text = fans.first().map_or(DASH.to_string(), |f| f.value_text());
            let detail = match fans.first() {
                Some(f) => format!("{} • {}", f.name, f.source),
                None if loaded => s.tr_x(none, &[]),
                None => String::new(),
            };
            (text, detail)
        };
        let (text, detail) = gauge(FanKind::Gpu, "FanNoGpu");
        st.set_gpu_fan_text(text.into());
        st.set_gpu_fan_detail(detail.into());
        let (text, detail) = gauge(FanKind::Chassis, "FanNoChassis");
        st.set_chassis_fan_text(text.into());
        st.set_chassis_fan_detail(detail.into());
        sync_vec(
            &self.fans,
            t.fans
                .iter()
                .map(|f| {
                    let key = if f.kind == FanKind::Gpu { "FanGpu" } else { "FanChassis" };
                    FanRow {
                        name: format!("{}: {}", s.tr_x(key, &[]), f.name).into(),
                        value: f.value_text().into(),
                        source: f.source.as_str().into(),
                    }
                })
                .collect(),
        );
        sync_vec(
            &self.thermals,
            t.components
                .iter()
                .map(|c| ThermalRow {
                    name: c.name.as_str().into(),
                    threshold: format!("{:.0}°C", c.max_temp_c).into(),
                    temp: format!("{:.1}°C", c.current_temp_c).into(),
                    status: c.status.label().into(),
                    tone: match c.status {
                        ThermalHealth::Cool | ThermalHealth::Optimal => "success",
                        ThermalHealth::Warm => "warning",
                        ThermalHealth::Hot => "danger",
                    }
                    .into(),
                })
                .collect(),
        );
    }

    pub fn sync_disks(&self, window: &MainWindow, s: &AppState) {
        let st = window.global::<DiskStore>();
        st.set_scanning(s.is_disk_scanning);
        st.set_loaded(s.disk_report.is_some());
        st.set_trim_inflight(s.disk_trim_inflight);
        let r = s.disk_report.clone().unwrap_or_default();
        st.set_trim_active(r.global_trim_active);
        let trim = if !r.global_trim_known {
            s.tr_x("DiskTrimUnknown", &[])
        } else if r.global_trim_active {
            s.tr_v(ViewTextKey::DiskGlobalTrimActive).to_string()
        } else {
            s.tr_v(ViewTextKey::DiskGlobalTrimDisabled).to_string()
        };
        // v1.7.0 fix: only claim DirectStorage when the probe actually detected it.
        st.set_trim_banner(if r.nvme_direct_storage_supported {
            format!("{} • {}", trim, s.tr_v(ViewTextKey::DiskDirectStorageSupported)).into()
        } else {
            trim.into()
        });
        sync_vec(
            &self.drives,
            r.drives
                .iter()
                .map(|d| DriveCard {
                    title: format!("Disk {}: {}", d.index, d.model).into(),
                    sub: if d.total_size_gb > 0.0 {
                        format!("{} • {:.1} GB", d.interface_type, d.total_size_gb)
                    } else {
                        format!("{} • —", d.interface_type)
                    }
                    .into(),
                    health: d.health_percentage.map_or(-1, |h| h as i32),
                    health_text: match d.health_percentage {
                        Some(h) => format!("{}: {}%", s.tr_v(ViewTextKey::DiskHealthStatus), h).into(),
                        None => format!("{}: {}", s.tr_v(ViewTextKey::DiskHealthStatus), DASH).into(),
                    },
                    status: d.status.as_str().into(),
                    writes: {
                        let value = match d.host_writes {
                            HostWrites::Reported(tb) => format!("{tb:.2} TB"),
                            HostWrites::NotAvailable => s.tr_v(ViewTextKey::DiskWritesNotAvailable).to_string(),
                            HostWrites::RequiresAdmin => s.tr_v(ViewTextKey::DiskWritesRequiresAdmin).to_string(),
                        };
                        format!("{}: {value}", s.tr_v(ViewTextKey::DiskLifetimeWrites)).into()
                    },
                    // 0 = not reported by the drive (no invented "brand new" reading).
                    hours: if d.power_on_hours == 0 {
                        format!("{}: {DASH}", s.tr_v(ViewTextKey::DiskPowerOnHours))
                    } else {
                        format!("{}: {} h", s.tr_v(ViewTextKey::DiskPowerOnHours), d.power_on_hours)
                    }
                    .into(),
                    temp: if d.temperature_c > 0.0 { format!("{:.0}°C", d.temperature_c).into() } else { DASH.into() },
                    tone: match d.health_percentage {
                        Some(h) if h >= 90 => "success",
                        Some(h) if h >= 75 => "warning",
                        Some(_) => "danger",
                        None => "muted",
                    }
                    .into(),
                })
                .collect(),
        );
    }
}

#[cfg(test)]
mod core_usage_tests {
    use super::{core_usage_display, DASH};

    #[test]
    fn unmeasured_core_usage_is_a_dash() {
        assert_eq!(core_usage_display(None), (0.0, DASH.to_string()));
        assert_eq!(core_usage_display(Some(0.0)), (0.02, "0.0%".to_string()));
        assert_eq!(core_usage_display(Some(55.0)).1, "55.0%");
    }
}
