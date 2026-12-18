//! Automation Center binder: auto-tune profiles + plan preview, memory trim, health
//! assessment and scheduled maintenance tasks.

use std::rc::Rc;

use slint::{ComponentHandle, VecModel};

use crate::app::AppState;
use crate::core::i18n::TextKey;
use crate::scanner::TweakState;
use crate::tools::automation::{AutoTuneProfile, MaintenanceTaskKind};

use super::super::ctx::Ctx;
use super::super::models::{new_model, sync_vec};
use super::super::{AutomationStore, ChipItem, MainWindow, MaintenanceRow, NamedProfileRow, RamAreaRow, RamCheckRow, RamProcRow};
use crate::core::ram::{fmt_bytes, protection, AutoDecision, CheckState, MemoryArea, Protection, ProtectionContext};

/// Programs shown in the RAM cleaner list (largest private memory first).
pub const RAM_PROCS_SHOWN: usize = 25;
/// Limits offered for the automatic mode.
pub const RAM_LIMIT_MB: [u32; 4] = [512, 1024, 2048, 4096];
pub const RAM_LIMIT_PCT: [u8; 4] = [5, 10, 15, 20];

pub const PROFILES: [(AutoTuneProfile, &str, TextKey); 4] = [
    (AutoTuneProfile::GamingLowLatency, "GamingLowLatency", TextKey::AutoProfileGaming),
    (AutoTuneProfile::ProAudioDpc, "ProAudioDpc", TextKey::AutoProfileAudio),
    (AutoTuneProfile::WorkstationStability, "WorkstationStability", TextKey::AutoProfileWorkstation),
    (AutoTuneProfile::LaptopBatterySaving, "LaptopBatterySaving", TextKey::LaptopBatteryPreset),
];

pub struct AutomationView {
    plan: Rc<VecModel<ChipItem>>,
    maintenance: Rc<VecModel<MaintenanceRow>>,
    ram_areas: Rc<VecModel<RamAreaRow>>,
    ram_procs: Rc<VecModel<RamProcRow>>,
    ram_checks: Rc<VecModel<RamCheckRow>>,
    ram_mb_chips: Rc<VecModel<ChipItem>>,
    ram_pct_chips: Rc<VecModel<ChipItem>>,
    named: Rc<VecModel<NamedProfileRow>>,
}

impl AutomationView {
    pub fn new(window: &MainWindow) -> Self {
        let st = window.global::<AutomationStore>();
        let (plan, a) = new_model();
        let (maintenance, b) = new_model();
        let (ram_areas, c) = new_model();
        let (ram_procs, d) = new_model();
        let (ram_checks, e) = new_model();
        let (ram_mb_chips, f) = new_model();
        let (ram_pct_chips, g) = new_model();
        let (named, h) = new_model();
        st.set_named_profiles(h);
        st.set_ram_mb_chips(f);
        st.set_ram_pct_chips(g);
        st.set_plan(a);
        st.set_maintenance(b);
        st.set_ram_areas(c);
        st.set_ram_procs(d);
        st.set_ram_checks(e);
        Self { plan, maintenance, ram_areas, ram_procs, ram_checks, ram_mb_chips, ram_pct_chips, named }
    }

    pub fn bind(&self, window: &MainWindow, ctx: &Ctx) {
        let st = window.global::<AutomationStore>();
        let c = ctx.clone();
        st.on_run_auto_tune(move || {
            c.act(|s| {
                let p = s.selected_auto_tune_profile;
                s.execute_auto_tune_profile(p);
            });
        });
        let c = ctx.clone();
        st.on_trim_memory(move || {
            c.act(|s| s.clean_ram());
        });
        let c = ctx.clone();
        st.on_ram_toggle_area(move |id| {
            if let Some(area) = MemoryArea::from_id(id.as_str()) {
                c.act(|s| {
                    let on = !s.ram_settings.is_selected(area);
                    s.set_ram_area(area, on);
                });
            }
        });
        let c = ctx.clone();
        st.on_ram_refresh(move || {
            c.act(|s| s.refresh_ram_processes());
        });
        let c = ctx.clone();
        st.on_ram_exclude(move |pid, on| {
            if let Ok(pid) = u32::try_from(pid) {
                c.act(|s| s.set_ram_excluded(pid, on));
            }
        });
        let c = ctx.clone();
        st.on_ram_clean_process(move |pid| {
            if let Ok(pid) = u32::try_from(pid) {
                c.act(|s| s.clean_ram_process(pid));
            }
        });
        let c = ctx.clone();
        st.on_ram_toggle_auto(move || {
            c.act(|s| {
                let on = !s.ram_settings.auto;
                s.set_ram_auto(on);
            });
        });
        let c = ctx.clone();
        st.on_ram_set_limit_mb(move |mb| {
            if let Ok(mb) = mb.as_str().parse::<u32>() {
                c.act(|s| s.set_ram_auto_limit_mb(mb));
            }
        });
        let c = ctx.clone();
        st.on_ram_set_limit_pct(move |pct| {
            if let Ok(pct) = pct.as_str().parse::<u8>() {
                c.act(|s| s.set_ram_auto_limit_pct(pct));
            }
        });
        let c = ctx.clone();
        st.on_ram_run_checks(move || {
            c.act(|s| s.refresh_ram_facts());
        });
        let c = ctx.clone();
        st.on_set_profile(move |id| {
            if let Some((p, _, _)) = PROFILES.iter().find(|(_, pid, _)| *pid == id.as_str()) {
                let p = *p;
                c.act(|s| s.selected_auto_tune_profile = p);
            }
        });
        let c = ctx.clone();
        st.on_assess_health(move || {
            c.act(|s| s.assess_system_health());
        });
        let c = ctx.clone();
        st.on_refresh_maintenance(move || {
            c.act(|s| s.refresh_maintenance_tasks());
        });
        let c = ctx.clone();
        st.on_toggle_maintenance(move |id| {
            if let Some(kind) = MaintenanceTaskKind::all().iter().copied().find(|k| k.task_name() == id.as_str()) {
                c.act(|s| s.toggle_maintenance_task(kind));
            }
        });
        self.bind_profiles(&st, ctx);
    }

    /// Named profiles: typing, save, switch (through the confirmation), rename, delete.
    fn bind_profiles(&self, st: &AutomationStore, ctx: &Ctx) {
        let c = ctx.clone();
        st.on_profile_name_edited(move |t| {
            let t = t.to_string();
            c.act(move |s| s.profiles.name_input = t);
        });
        let c = ctx.clone();
        st.on_profile_toggle_mode(move || {
            c.act(|s| s.profiles.with_mode = !s.profiles.with_mode);
        });
        let c = ctx.clone();
        st.on_profile_save_selection(move || {
            c.act(|s| s.save_selection_as_profile());
        });
        let c = ctx.clone();
        st.on_profile_save_preset(move || {
            c.act(|s| s.save_preset_as_profile());
        });
        let c = ctx.clone();
        st.on_profile_switch(move |id| {
            let id = id.to_string();
            c.act(move |s| s.request_profile_switch(&id));
        });
        let c = ctx.clone();
        st.on_profile_rename(move |id| {
            let id = id.to_string();
            c.act(move |s| s.rename_profile(&id));
        });
        let c = ctx.clone();
        st.on_profile_delete(move |id| {
            let id = id.to_string();
            c.act(move |s| s.delete_profile(&id));
        });
    }

    fn sync_profiles(&self, st: &AutomationStore, s: &AppState) {
        let page = &s.profiles;
        st.set_profile_name(page.name_input.as_str().into());
        st.set_profile_with_mode(page.with_mode);
        st.set_profile_mode_text(s.tr_x("ProfileWithMode", &[&s.mode_choice_name(s.current_mode_choice())]).into());
        let picked = s.selection_for_profile().len();
        st.set_profile_save_text(s.tr_x("ProfileSaveSelection", &[&picked.to_string()]).into());
        let (_, _, plabel) = PROFILES.iter().find(|(p, _, _)| *p == s.selected_auto_tune_profile).copied().unwrap_or(PROFILES[0]);
        st.set_profile_preset_text(s.tr_x("ProfileSavePreset", &[s.tr(plabel)]).into());
        st.set_profile_can_save(!page.name_input.trim().is_empty() && (picked > 0 || page.with_mode));
        st.set_profiles_busy(page.switching || page.load_error.is_some());
        let note = match &page.load_error {
            Some(e) => s.tr_x("ProfileLoadError", &[e]),
            None => page.note.clone(),
        };
        st.set_profiles_note(note.into());
        let active = page.store.active.as_deref();
        sync_vec(
            &self.named,
            page.store
                .profiles
                .iter()
                .map(|p| {
                    let mut detail = match p.preset {
                        Some(preset) => {
                            let (_, _, k) = PROFILES.iter().find(|(x, _, _)| *x == preset).copied().unwrap_or(PROFILES[0]);
                            s.tr_x("ProfileDetailPreset", &[s.tr(k)])
                        }
                        None => s.tr_x("ProfileDetailTweaks", &[&p.tweak_ids.len().to_string()]),
                    };
                    if let Some(m) = p.mode.as_deref().and_then(crate::app::profiles::ModeChoice::parse) {
                        detail.push_str(" · ");
                        detail.push_str(&s.tr_x("ProfileDetailMode", &[&s.mode_choice_name(m)]));
                    }
                    NamedProfileRow {
                        id: p.id.as_str().into(),
                        name: s.profile_name(p).into(),
                        detail: detail.into(),
                        active: active == Some(p.id.as_str()),
                    }
                })
                .collect(),
        );
    }

    pub fn sync(&self, window: &MainWindow, s: &AppState) {
        let st = window.global::<AutomationStore>();
        st.set_running(s.is_running_automation);
        st.set_assessing(s.is_assessing_health);
        st.set_maintenance_busy(s.maintenance_inflight);
        let (_, pid, plabel) = PROFILES.iter().find(|(p, _, _)| *p == s.selected_auto_tune_profile).copied().unwrap_or(PROFILES[0]);
        st.set_profile(pid.into());
        st.set_profile_label(s.tr(plabel).into());

        let plan = s.preset_plan(s.selected_auto_tune_profile);
        st.set_plan_count(plan.recommended_tweak_ids.len() as i32);
        // The whole list is shown (2.0: a preset always shows what it picks).
        st.set_plan_more(0);
        st.set_plan_note(if plan.skipped_on_this_pc.is_empty() {
            Default::default()
        } else {
            s.tr_x("PresetSkippedLaptop", &[&plan.skipped_on_this_pc.len().to_string()]).into()
        });
        sync_vec(
            &self.plan,
            plan.recommended_tweak_ids
                .iter()
                .filter_map(|id| s.tweaks.iter().find(|t| &t.id == id))
                .map(|t| {
                    let opt = s.get_tweak_scan(&t.id).is_some_and(|r| r.current_state == TweakState::AlreadyOptimized);
                    ChipItem {
                        id: t.id.as_str().into(),
                        label: format!("{} {}", if opt { "✓" } else { "•" }, s.tweak_title(&t.id, &t.title)).into(),
                        active: opt,
                    }
                })
                .collect(),
        );

        match &s.auto_tune_result {
            Some(r) => {
                st.set_has_result(true);
                st.set_result_message(r.message.as_str().into());
                st.set_result_duration(format!("{} ms", r.duration_ms).into());
                st.set_result_applied(r.tweaks_applied as i32);
                st.set_result_failed(r.tweaks_failed as i32);
            }
            None => st.set_has_result(false),
        }
        match &s.last_ram_report {
            Some(r) => {
                st.set_has_trim(true);
                let mut lines = crate::core::ram::report_lines(r, s.language);
                if r.automatic {
                    lines.insert(0, s.tr_x("RamResAuto", &[]));
                }
                // The largest changes are listed first; the rest are counted.
                let extra = r.processes.len().saturating_sub(RAM_PROCS_SHOWN);
                if extra > 0 {
                    let took = lines.pop();
                    lines.truncate(lines.len() - extra);
                    lines.push(s.tr_x("RamResMore", &[&extra.to_string()]));
                    lines.extend(took);
                }
                st.set_trim_text(lines.join("\n").into());
            }
            None => st.set_has_trim(false),
        }
        self.sync_ram(&st, s);
        self.sync_profiles(&st, s);
        match &s.system_health_assessment {
            Some(h) => {
                st.set_has_health(true);
                st.set_health_grade(format!("{} (Score: {}/100)", h.overall_grade.badge_text(), h.score).into());
                st.set_health_detail(
                    format!("Telemetry: {} • Latency: {} • Services: {}", h.telemetry_leak_grade, h.dpc_latency_grade, h.bloat_services_grade).into(),
                );
            }
            None => st.set_has_health(false),
        }
        sync_vec(
            &self.maintenance,
            s.maintenance_tasks
                .iter()
                .map(|t| MaintenanceRow {
                    id: t.kind.task_name().into(),
                    name: t.task_name.as_str().into(),
                    desc: if t.kind == MaintenanceTaskKind::DailyMemoryPurge {
                        s.tr_x("RamOldTaskDesc", &[])
                    } else {
                        t.kind.description().to_string()
                    }
                    .into(),
                    schedule: t.schedule.as_str().into(),
                    installed: t.is_installed,
                })
                .collect(),
        );
    }

    fn sync_ram(&self, st: &AutomationStore, s: &AppState) {
        let cfg = &s.ram_settings;
        sync_vec(
            &self.ram_areas,
            MemoryArea::ALL
                .iter()
                .map(|a| RamAreaRow {
                    id: a.id().into(),
                    title: s.tr_x(a.title_key(), &[]).into(),
                    cost: s.tr_x(a.cost_key(), &[]).into(),
                    on: cfg.is_selected(*a),
                })
                .collect(),
        );
        st.set_ram_now(match &s.ram_snapshot {
            Some(snap) => {
                let na = || s.tr_x("RamNa", &[]);
                let b = |v: Option<u64>| v.map(|x| fmt_bytes(x, s.language)).unwrap_or_else(na);
                let mut line = s.tr_x(
                    "RamNow",
                    &[&b(snap.available), &b(snap.total), &b(snap.standby), &b(snap.modified), &b(snap.file_cache)],
                );
                if let Some(note) = &snap.lists_note {
                    line.push_str(" • ");
                    line.push_str(&s.tr_x("RamListsNa", &[note]));
                }
                line.into()
            }
            None => "".into(),
        });

        st.set_ram_procs_loading(s.ram_procs_loading);
        let (rows, note) = match &s.ram_processes {
            Some(Ok(procs)) => {
                let ctx = ProtectionContext {
                    own_pid: std::process::id(),
                    foreground_pid: s.ram_foreground,
                    excluded: &cfg.excluded,
                };
                let mut sorted: Vec<_> = procs.iter().filter(|p| p.pid > 0).collect();
                sorted.sort_by_key(|p| std::cmp::Reverse(p.private_bytes));
                let na = s.tr_x("RamNa", &[]);
                let rows = sorted
                    .iter()
                    .take(RAM_PROCS_SHOWN)
                    .map(|p| {
                        let prot = protection(p, &ctx);
                        let outside = p.private_outside_ws().map(|x| fmt_bytes(x, s.language)).unwrap_or_else(|| na.clone());
                        RamProcRow {
                            pid: p.pid as i32,
                            name: p.name.as_str().into(),
                            path: p.exe_path.clone().unwrap_or_default().into(),
                            sizes: s
                                .tr_x("RamProcSizes", &[&fmt_bytes(p.private_bytes, s.language), &fmt_bytes(p.working_set, s.language), &outside])
                                .into(),
                            note: prot.text_key().map(|k| s.tr_x(k, &[])).unwrap_or_default().into(),
                            protected: prot.is_protected(),
                            excluded: prot == Protection::Excluded,
                            // Only by full path, and never the always-excluded kinds.
                            can_exclude: p.exe_path.is_some()
                                && matches!(prot, Protection::None | Protection::Excluded | Protection::Foreground),
                        }
                    })
                    .collect();
                let note = if sorted.len() > RAM_PROCS_SHOWN {
                    s.tr_x("RamProcsShown", &[&RAM_PROCS_SHOWN.to_string(), &sorted.len().to_string()])
                } else {
                    String::new()
                };
                (rows, note)
            }
            Some(Err(e)) => (Vec::new(), s.tr_x("RamProcsNotRead", &[e])),
            None => (Vec::new(), String::new()),
        };
        sync_vec(&self.ram_procs, rows);
        st.set_ram_procs_note(note.into());

        st.set_ram_auto(cfg.auto);
        sync_vec(
            &self.ram_mb_chips,
            RAM_LIMIT_MB
                .iter()
                .map(|mb| ChipItem {
                    id: mb.to_string().into(),
                    label: fmt_bytes(u64::from(*mb) << 20, s.language).into(),
                    active: cfg.auto_limit_mb == *mb,
                })
                .collect(),
        );
        sync_vec(
            &self.ram_pct_chips,
            RAM_LIMIT_PCT
                .iter()
                .map(|p| ChipItem {
                    id: p.to_string().into(),
                    label: s.tr_x("RamPercent", &[&p.to_string()]).into(),
                    active: cfg.auto_limit_pct == *p,
                })
                .collect(),
        );
        let limit = fmt_bytes(cfg.auto_limit_bytes(s.ram_snapshot.as_ref().and_then(|x| x.total)), s.language);
        st.set_ram_auto_state(
            match (&s.ram_auto_state, cfg.auto) {
                (_, false) => String::new(),
                (None, true) => s.tr_x("RamAutoWaiting", &[&limit]),
                (Some(d), true) => match d {
                    AutoDecision::Off => String::new(),
                    AutoDecision::NothingTicked => s.tr_x("RamAutoNothingTicked", &[]),
                    AutoDecision::NotMeasured => s.tr_x("RamAutoNotMeasured", &[]),
                    AutoDecision::Enough => s.tr_x("RamAutoEnough", &[&limit]),
                    AutoDecision::TooSoon { wait_secs } => s.tr_x("RamAutoTooSoon", &[&wait_secs.to_string()]),
                    AutoDecision::Paused(name) => s.tr_x("RamAutoPaused", &[name]),
                    AutoDecision::Run(_) => s.tr_x("RamAutoCleaned", &[&limit]),
                },
            }
            .into(),
        );

        st.set_ram_checks_loading(s.ram_facts_loading);
        sync_vec(
            &self.ram_checks,
            s.ram_facts
                .as_ref()
                .map(|f| {
                    crate::core::ram::ram_checks(f, s.language)
                        .into_iter()
                        .map(|c| RamCheckRow {
                            text: c.text.into(),
                            tone: match c.state {
                                CheckState::Good => "good",
                                CheckState::Advice => "advice",
                                CheckState::Unknown => "unknown",
                            }
                            .into(),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        );
    }
}
