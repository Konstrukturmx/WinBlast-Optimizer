//! Windows settings binder: builds localized rows from `AppState` and forwards clicks.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::wintune::{
    is_list, power_label, satisfies, WinTuneFilter, PAGES, TIME_CHOICES,
};
use crate::app::AppState;
use crate::core::extra_i18n::trf;
use crate::core::wintune_catalog::{
    self as wt, Kind, Restart, SettingDefinition, SettingOp, SettingRisk, SettingValue,
};
use crate::core::wintune_i18n as texts;
use crate::hardware::power::PowerSettingInfo;
use crate::scanner::wintune_scanner::{Blocked, SettingState};

use super::super::ctx::Ctx;
use super::super::models::{new_model, sync_vec};
use super::super::{MainWindow, WinTuneRow, WinTuneStore, WinTuneTab};

/// Labels of a list and the model made from them.
type CachedList = (Vec<SharedString>, ModelRc<SharedString>);

pub struct WinTuneView {
    rows: Rc<VecModel<WinTuneRow>>,
    tabs: Rc<VecModel<WinTuneTab>>,
    /// Option models per list, reused while unchanged: a new model would make every row look
    /// changed on each tick and close an open dropdown.
    lists: RefCell<HashMap<String, CachedList>>,
}

/// Badge text and tone of a risk level.
fn risk_badge(
    risk: SettingRisk,
    t: &dyn Fn(&str) -> SharedString,
) -> (SharedString, SharedString) {
    match risk {
        SettingRisk::Normal => (SharedString::new(), SharedString::new()),
        SettingRisk::Expert => (t("WtRiskExpert"), "warning".into()),
        SettingRisk::Security => (t("WtRiskSecurity"), "danger".into()),
    }
}

/// Values behind the entries of a power list, in display order.
pub fn power_list(def: &SettingDefinition, info: Option<&PowerSettingInfo>) -> Vec<u32> {
    if def.power.as_ref().is_some_and(|p| p.time) {
        let fits = |v: &u32| {
            info.and_then(|i| i.range).is_none_or(|(min, max)| *v >= min && *v <= max)
        };
        return TIME_CHOICES.into_iter().filter(fits).collect();
    }
    info.map(|i| i.choices.iter().map(|(v, _)| *v).collect()).unwrap_or_default()
}

/// What choosing each option writes, one line per operation.
fn writes_text(s: &AppState, def: &SettingDefinition) -> String {
    let lang = s.language;
    if let Some(p) = &def.power {
        return std::iter::once(&p.setting)
            .chain(&p.also)
            .map(|g| format!("powercfg: {} / {g}", p.subgroup))
            .collect::<Vec<_>>()
            .join("\n");
    }
    let mut out = Vec::new();
    for o in &def.options {
        out.push(format!("{}:", texts::option(def, o, lang)));
        for op in def.effective_ops(o) {
            out.push(match &op {
                SettingOp::Dword { key, name, value, .. } => format!("  {key}\\{name} = {value}"),
                SettingOp::Text { key, name, value, .. } => format!("  {key}\\{name} = \"{value}\""),
                SettingOp::Time { key, name, days, .. } => {
                    format!("  {key}\\{name} = {}", trf(lang, "WtDaysFromNow", &[&days.to_string()]))
                }
                SettingOp::Absent { key, name, .. } => {
                    format!("  {key}\\{name}: {}", trf(lang, "WtRemoved", &[]))
                }
                SettingOp::Entry { key, name, entry, value, .. } => {
                    format!("  {key}\\{name} : {entry}={value}")
                }
                SettingOp::Item { key, name, prefix, item, present, .. } => {
                    let sign = if *present { '+' } else { '-' };
                    format!("  {key}\\{name} : {prefix} {sign}{item}")
                }
                SettingOp::Bit { key, name, byte, mask, bits, .. } => {
                    format!("  {key}\\{name} [{byte}] & 0x{mask:02X} = 0x{bits:02X}")
                }
                SettingOp::Service { service, start, .. } => format!("  {service}: Start = {start}"),
                SettingOp::Flag { key, name, mask, set, .. } => {
                    format!("  {key}\\{name} & {mask} = {}", if *set { *mask } else { 0 })
                }
                SettingOp::Protection { on, .. } => {
                    format!("  {} -Drive C:\\", if *on { "Enable-ComputerRestore" } else { "Disable-ComputerRestore" })
                }
                SettingOp::Task { task, enabled, .. } => {
                    let key = if *enabled { "StateEnabled" } else { "StateDisabled" };
                    format!("  {task}: {}", super::super::i18n::lookup(lang, key))
                }
            });
        }
    }
    out.join("\n")
}

impl WinTuneView {
    pub fn new(window: &MainWindow) -> Self {
        let (rows, rows_rc) = new_model();
        let (tabs, tabs_rc) = new_model();
        let st = window.global::<WinTuneStore>();
        st.set_rows(rows_rc);
        st.set_tabs(tabs_rc);
        Self { rows, tabs, lists: RefCell::new(HashMap::new()) }
    }

    pub fn bind(&self, window: &MainWindow, ctx: &Ctx) {
        let st = window.global::<WinTuneStore>();
        let c = ctx.clone();
        st.on_set_tab(move |i| {
            c.act(|s| {
                if let Some((page, _)) = usize::try_from(i).ok().and_then(|i| PAGES.get(i)) {
                    s.wintune.page = Some(*page);
                    s.wintune.query.clear();
                }
            });
        });
        let c = ctx.clone();
        st.on_query_edited(move |t| {
            c.act(|s| s.wintune.query = t.to_string());
        });
        let c = ctx.clone();
        st.on_set_filter(move |i| {
            c.act(|s| {
                s.wintune.filter = match i {
                    1 => WinTuneFilter::Changed,
                    2 => WinTuneFilter::Differs,
                    3 => WinTuneFilter::Restart,
                    _ => WinTuneFilter::All,
                };
            });
        });
        let c = ctx.clone();
        st.on_refresh(move || {
            c.act(|s| s.scan_wintune_async());
        });
        let c = ctx.clone();
        st.on_apply_recommended(move || {
            c.act(|s| s.apply_wintune_recommended());
        });
        let c = ctx.clone();
        st.on_choose(move |id, dc, i| {
            c.act(|s| {
                let (Some(def), Ok(i)) = (wt::find(&id), usize::try_from(i)) else { return };
                match def.kind {
                    Kind::Choice => {
                        if let Some(o) = def.options.get(i) {
                            s.set_wintune(&id, SettingValue::Option(o.id.clone()));
                        }
                    }
                    Kind::Power => {
                        let info = s.wintune.data.live.get(id.as_str()).and_then(|l| l.power.clone());
                        if let Some(v) = power_list(def, info.as_ref()).get(i) {
                            s.set_wintune_power(&id, dc, *v);
                        }
                    }
                }
            });
        });
        let c = ctx.clone();
        st.on_enter_number(move |id, dc, t| {
            c.act(|s| s.set_wintune_number(&id, dc, &t));
        });
        let c = ctx.clone();
        st.on_step_number(move |id, dc, n| {
            c.act(|s| s.step_wintune(&id, dc, n));
        });
        let c = ctx.clone();
        st.on_undo(move |id| {
            c.act(|s| s.undo_wintune(&id));
        });
        let c = ctx.clone();
        st.on_use_default(move |id| {
            c.act(|s| {
                if let Some(v) = wt::find(&id).and_then(|d| s.wintune_default(d)) {
                    s.set_wintune(&id, v);
                }
            });
        });
        let c = ctx.clone();
        st.on_open_page(move |id| {
            let Some(page) = wt::find(&id).and_then(|d| d.open.as_deref()) else { return };
            if let Err(e) = crate::core::process::open_windows_page(page) {
                c.act(|s| {
                    s.wintune.errors.insert(id.to_string(), e.to_string());
                });
            }
        });
        let c = ctx.clone();
        st.on_toggle_expanded(move |id| {
            c.act(|s| {
                let open = s.wintune.expanded.as_deref() == Some(id.as_str());
                s.wintune.expanded = (!open).then(|| id.to_string());
            });
        });
        let c = ctx.clone();
        st.on_confirm(move |yes| {
            c.act(|s| s.confirm_wintune(yes));
        });
        let c = ctx.clone();
        st.on_finish_import(move |apply| {
            c.act(|s| s.finish_wintune_import(apply));
        });
    }

    fn list(&self, key: String, labels: Vec<SharedString>) -> ModelRc<SharedString> {
        let mut lists = self.lists.borrow_mut();
        if let Some((old, model)) = lists.get(&key) {
            if *old == labels {
                return model.clone();
            }
        }
        let model = ModelRc::from(Rc::new(VecModel::from(labels.clone())));
        lists.insert(key, (labels, model.clone()));
        model
    }

    fn row(&self, s: &AppState, def: &SettingDefinition) -> WinTuneRow {
        let lang = s.language;
        let t = |k: &str| SharedString::from(trf(lang, k, &[]));
        let live = s.wintune.data.live.get(&def.id);
        let info = live.and_then(|l| l.power.as_ref());
        let expanded = s.wintune.expanded.as_deref() == Some(def.id.as_str());
        let changed = s.wintune.data.changed.contains(&def.id);
        let mut row = WinTuneRow {
            id: def.id.as_str().into(),
            title: texts::title(def, lang).into(),
            text: texts::text(def, lang).into(),
            index: -1,
            index_dc: -1,
            changed,
            busy: s.wintune.busy.as_deref() == Some(def.id.as_str()),
            locked: s.wintune_locked() || live.is_none_or(|l| l.scan.blocked.is_some()),
            expanded,
            error: s.wintune.errors.get(&def.id).map(String::as_str).unwrap_or("").into(),
            restart: match def.restart {
                Restart::None => SharedString::new(),
                Restart::Explorer => t("WtRestartExplorer"),
                Restart::Signout => t("WtRestartSignout"),
                Restart::Reboot => t("WtRestartReboot"),
            },
            has_impact: def.impact.is_some(),
            can_open: def.open.is_some(),
            ..Default::default()
        };
        (row.risk, row.risk_tone) = risk_badge(def.risk, &t);
        if let Some(i) = def.impact {
            (row.heat, row.fan, row.speed) = (i.heat.into(), i.fan.into(), i.speed.into());
        }
        if expanded {
            let tested = crate::core::catalog::tested_text(lang, &def.id);
            row.writes = format!("{}\n{tested}", writes_text(s, def)).into();
        }
        if let Some(v) = def.recommended_value() {
            row.recommended_text = trf(lang, "WtRecommended", &[&s.wintune_value_text(def, &v)]).into();
        }
        if let Some(v) = s.wintune_default(def) {
            row.default_text = trf(lang, "WtDefault", &[&s.wintune_value_text(def, &v)]).into();
            row.can_default = live.is_some_and(|l| !satisfies(&l.scan.state, &v))
                && def.risk_of(&v) == SettingRisk::Normal;
        }
        if let Some(owners) = s.wintune.data.owners.get(&def.id) {
            let names: Vec<&str> = owners.iter().map(|o| texts::owner_title(o, lang)).collect();
            row.owners = trf(lang, "WtAlsoBy", &[&names.join(", ")]).into();
        }
        if let Some(m) = &def.member_of {
            row.part_of = trf(lang, "WtPartOf", &[texts::owner_title(m, lang)]).into();
        }
        if let Some(names) = s.wintune.data.dependents.get(&def.id) {
            row.needed_by = trf(lang, "WtNeededBy", &[&names.join(", ")]).into();
        }
        let Some(live) = live else { return row };
        row.blocked = match &live.scan.blocked {
            Some(Blocked::ManagedByPolicy(p)) => trf(lang, "WtErrPolicy", &[p]).into(),
            Some(Blocked::OtherUser) => t("WtErrOtherUser"),
            Some(Blocked::CoolingMode) => t("WtErrCooling"),
            Some(Blocked::RemoteSession) => t("WtErrRemote"),
            None => SharedString::new(),
        };
        match &live.scan.state {
            SettingState::Unreadable(e) => {
                row.state = trf(lang, "WtUnreadable", &[e]).into();
                row.state_tone = "danger".into();
            }
            SettingState::NotApplicable(_) => {
                row.state = t("WtErrNotAvailable");
                row.state_tone = "muted".into();
            }
            state if def.read_only => {
                row.state = match state {
                    SettingState::Option(o) => {
                        s.wintune_value_text(def, &SettingValue::Option(o.clone())).into()
                    }
                    SettingState::NotSet => t("WtNotSet"),
                    _ => t("WtCustom"),
                };
                row.state_tone = "muted".into();
            }
            SettingState::Option(_) | SettingState::Custom | SettingState::NotSet => {
                row.control = 1;
                let labels =
                    def.options.iter().map(|o| texts::option(def, o, lang).into()).collect();
                row.options = self.list(def.id.clone(), labels);
                row.current = t("WtCustom");
                match &live.scan.state {
                    SettingState::NotSet => {
                        row.current = t("WtNotSet");
                    }
                    SettingState::Option(o) => {
                        let risk = def.risk_of(&SettingValue::Option(o.clone()));
                        (row.risk, row.risk_tone) = risk_badge(risk, &t);
                        row.index = def.options.iter().position(|x| x.id == *o).map_or(-1, |i| i as i32);
                    }
                    // "Custom" is shown by the list itself.
                    _ => {}
                }
            }
            SettingState::Power { ac, dc } => {
                row.show_dc = s.wintune.data.has_battery;
                if is_list(def, info) {
                    row.control = 2;
                    let values = power_list(def, info);
                    let labels: Vec<SharedString> =
                        values.iter().map(|v| power_label(def, info, *v, lang).into()).collect();
                    let model = self.list(def.id.clone(), labels);
                    row.options = model.clone();
                    row.options_dc = model;
                    let side = |v: &Option<u32>| match v {
                        Some(v) => (
                            values.iter().position(|x| x == v).map_or(-1, |i| i as i32),
                            SharedString::from(power_label(def, info, *v, lang)),
                        ),
                        None => (-1, t("WtSideUnreadable")),
                    };
                    (row.index, row.current) = side(ac);
                    (row.index_dc, row.current_dc) = side(dc);
                } else {
                    row.control = 3;
                    let side = |v: &Option<u32>| v.map(|v| v.to_string()).unwrap_or_default().into();
                    row.number = side(ac);
                    row.number_dc = side(dc);
                    row.unit = info.map(|i| i.unit.as_str()).unwrap_or("").into();
                }
            }
        }
        row
    }

    pub fn sync(&self, window: &MainWindow, s: &AppState) {
        let st = window.global::<WinTuneStore>();
        let lang = s.language;
        let w = &s.wintune;
        let searching = !w.query.trim().is_empty();
        sync_vec(
            &self.tabs,
            PAGES
                .iter()
                .map(|(p, key)| WinTuneTab {
                    label: trf(lang, key, &[]).into(),
                    active: !searching && *p == w.page(),
                })
                .collect(),
        );
        let (defs, hidden) = s.wintune_visible();
        let mut rows = Vec::with_capacity(defs.len() + 8);
        let mut group = "";
        for d in defs.iter().filter(|_| w.loaded) {
            if d.group != group {
                group = &d.group;
                rows.push(WinTuneRow {
                    is_header: true,
                    header: texts::group(group, lang).into(),
                    ..Default::default()
                });
            }
            rows.push(self.row(s, d));
        }
        sync_vec(&self.rows, rows);
        if st.get_query() != w.query.as_str() {
            st.set_query(w.query.as_str().into());
        }
        st.set_filter(match w.filter {
            WinTuneFilter::All => 0,
            WinTuneFilter::Changed => 1,
            WinTuneFilter::Differs => 2,
            WinTuneFilter::Restart => 3,
        });
        let on_power = !searching && w.page() == wt::Page::Power && !w.data.plan.is_empty();
        st.set_plan(if on_power { trf(lang, "WtPlan", &[&w.data.plan]).into() } else { "".into() });
        st.set_hidden_note(if w.loaded && hidden > 0 {
            trf(lang, "WtHidden", &[&hidden.to_string()]).into()
        } else {
            "".into()
        });
        st.set_recommended_count(if searching { 0 } else { s.wintune_recommended().len() as i32 });
        st.set_loaded(w.loaded);
        st.set_scanning(w.scanning);
        st.set_locked(s.wintune_locked());
        st.set_page_empty(!searching && w.filter == WinTuneFilter::All);

        match &w.import {
            Some(values) => {
                let (known, unknown) = wt::split_known(wt::catalog(), values);
                let risky: Vec<&str> = known
                    .iter()
                    .filter_map(|(id, v)| Some((wt::find(id)?, v)))
                    .filter(|(d, v)| d.risk_of(v) != SettingRisk::Normal)
                    .map(|(d, _)| texts::title(d, lang))
                    .collect();
                st.set_import_title(trf(lang, "WtImportTitle", &[&values.len().to_string()]).into());
                st.set_import_risky(if risky.is_empty() {
                    "".into()
                } else {
                    trf(lang, "WtImportRisky", &[&risky.len().to_string(), &risky.join(", ")]).into()
                });
                st.set_import_unknown(if unknown.is_empty() {
                    "".into()
                } else {
                    let ids: Vec<&str> = unknown.keys().map(String::as_str).collect();
                    trf(lang, "WtImportUnknown", &[&ids.join(", ")]).into()
                });
                st.set_import_visible(true);
            }
            None => st.set_import_visible(false),
        }
        match w.confirm.as_ref().and_then(|(id, v)| Some((wt::find(id)?, v))) {
            Some((def, v)) => {
                st.set_confirm_title(trf(lang, "WtConfirmTitle", &[texts::title(def, lang)]).into());
                let value = s.wintune_value_text(def, v);
                st.set_confirm_value(trf(lang, "WtConfirmTo", &[&value]).into());
                st.set_confirm_warning(texts::warning_of(def, v, lang).into());
                st.set_confirm_visible(true);
            }
            None => st.set_confirm_visible(false),
        }
    }
}
