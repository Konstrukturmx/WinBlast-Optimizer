//! Diff preview model: turns pending/inspected TweakActions into localized before/after rows
//! for the Slint `DiffModal` overlay (port of the v1.6.1 Rune diff_modal widget logic).

use crate::app::AppState;
use crate::core::i18n::TextKey;
use crate::core::risk::TweakAction;

/// Colour tone of a diff row's summary line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Success,
    Warning,
    Danger,
}

impl Tone {
    pub fn as_str(self) -> &'static str {
        match self {
            Tone::Success => "success",
            Tone::Warning => "warning",
            Tone::Danger => "danger",
        }
    }
}

struct Tones {
    success: Tone,
    warning: Tone,
    danger: Tone,
}

const TONES: Tones = Tones { success: Tone::Success, warning: Tone::Warning, danger: Tone::Danger };

/// One rendered diff entry. Pair rows fill `left`/`right`; single rows fill `summary`.
#[derive(Debug, Clone, PartialEq)]
pub struct DiffRow {
    pub header: String,
    pub left: String,
    pub right: String,
    pub summary: String,
    pub tone: Tone,
    pub is_pair: bool,
    /// What Windows has now (preview of pending changes only; empty while it is read).
    pub now: String,
}

fn diff_pair_card(_p: &Tones, header: String, left: String, right: String) -> DiffRow {
    DiffRow { header, left, right, summary: String::new(), tone: Tone::Success, is_pair: true, now: String::new() }
}

fn diff_single_card(_p: &Tones, header: String, summary: String, accent: Tone) -> DiffRow {
    DiffRow { header, left: String::new(), right: String::new(), summary, tone: accent, is_pair: false, now: String::new() }
}

fn header_with_dir(s: &AppState, base: String, is_revert: bool) -> String {
    if is_revert {
        format!("[{}] {}", s.tr(TextKey::RevertLabel), base)
    } else {
        base
    }
}

fn directed_pair(
    s: &AppState,
    default_label: TextKey,
    default_val: impl std::fmt::Display,
    target_label: TextKey,
    target_val: impl std::fmt::Display,
    is_revert: bool,
) -> (String, String) {
    let def_str = format!("{} {}", s.tr(default_label), default_val);
    let tgt_str = format!("{} {}", s.tr(target_label), target_val);
    if is_revert {
        (tgt_str, def_str)
    } else {
        (def_str, tgt_str)
    }
}

/// Title and rows for the diff modal: the inspected tweak if any, else staged items, else pending actions.
pub fn diff_view(s: &AppState) -> (String, Vec<DiffRow>) {
    if let Some(plan) = &s.profiles.pending {
        return (s.tr_x("ProfileSwitchTitle", &[&plan.name]), profile_confirm_rows(s, plan));
    }
    if let (true, Some(report)) = (s.show_batch_report, s.last_batch_report.as_ref()) {
        if let Some(done) = s.profiles.last.as_ref().filter(|d| d.report.batch_id == report.batch_id) {
            let mut rows = report_rows(s, report);
            rows.extend(profile_result_rows(s, done));
            return (s.tr_x("ProfileReportTitle", &[&done.plan.name]), rows);
        }
        return (s.tr_x("ReportTitle", &[]), report_rows(s, report));
    }
    if let Some((ref title, ref actions)) = s.inspected_tweak {
        let items: Vec<(TweakAction, bool)> = actions.iter().map(|a| (a.clone(), false)).collect();
        (format!("{} — {}", s.tr(TextKey::DiffModalTitle), title), rows_for(&items, s))
    } else if !s.pending_items.is_empty() {
        let mut rows = rows_for(&s.pending_items, s);
        if s.preview_now.len() == rows.len() {
            for (row, now) in rows.iter_mut().zip(&s.preview_now) {
                row.now = now.clone();
            }
        }
        (s.tr(TextKey::DiffModalTitle).to_string(), rows)
    } else {
        let fallback: Vec<(TweakAction, bool)> =
            s.pending_actions.iter().map(|a| (a.clone(), false)).collect();
        (s.tr(TextKey::DiffModalTitle).to_string(), rows_for(&fallback, s))
    }
}

/// One line per tweak of the last batch: applied, already set, failed (why) or left out.
pub fn report_rows(s: &AppState, report: &crate::executor::engine::BatchReport) -> Vec<DiffRow> {
    use crate::executor::engine::TweakOutcome;
    report
        .results
        .iter()
        .map(|(id, outcome)| {
            let fallback = s.tweaks.iter().find(|t| &t.id == id).map_or(id.as_str(), |t| t.title.as_str());
            let header = s.tweak_title(id, fallback).to_string();
            let (summary, tone) = match outcome {
                TweakOutcome::Applied { verified: true, .. } => {
                    let text = s.tr_x("ReportApplied", &[]);
                    match s.restart_label(id) {
                        Some(restart) => (format!("{text} · {restart}"), Tone::Warning),
                        None => (text, Tone::Success),
                    }
                }
                TweakOutcome::Applied { verified: false, .. } => (s.tr_x("ReportAppliedUnverified", &[]), Tone::Warning),
                TweakOutcome::Unchanged => (s.tr_x("ReportUnchanged", &[]), Tone::Success),
                TweakOutcome::Failed(why) => (
                    s.tr_x("ReportFailed", &[&crate::core::status_i18n::localize_error_text(s.language, why)]),
                    Tone::Danger,
                ),
                TweakOutcome::Conflict => (s.tr_x("ReportConflict", &[]), Tone::Warning),
            };
            diff_single_card(&TONES, header, summary, tone)
        })
        .collect()
}

fn title_of<'a>(s: &'a AppState, id: &'a str) -> &'a str {
    let fallback = s.tweaks.iter().find(|t| t.id == id).map_or(id, |t| t.title.as_str());
    s.tweak_title(id, fallback)
}

fn titles(s: &AppState, ids: &[String]) -> String {
    ids.iter().map(|id| title_of(s, id)).collect::<Vec<_>>().join(", ")
}

/// Rows about tweaks a switch leaves out, and where to undo it; shared by confirmation and result.
fn profile_note_rows(s: &AppState, plan: &crate::app::profiles::SwitchPlan, rows: &mut Vec<DiffRow>) {
    let groups: [(&[String], &str, Tone); 4] = [
        (&plan.skipped_laptop, "ProfileSkippedLaptop", Tone::Warning),
        (&plan.skipped_unknown, "ProfileSkippedUnknown", Tone::Warning),
        (&plan.skipped_unfit, "ProfileSkippedUnfit", Tone::Warning),
        (&plan.refused, "ProfileRefused", Tone::Danger),
    ];
    for (ids, key, tone) in groups {
        if !ids.is_empty() {
            // Retired ids have no title; they are shown as they are stored.
            rows.push(diff_single_card(&TONES, s.tr_x(key, &[&ids.len().to_string()]), titles(s, ids), tone));
        }
    }
    rows.push(diff_single_card(&TONES, s.tr_x("ProfileHistoryHeader", &[]), s.tr_x("ProfileUndoNote", &[]), Tone::Success));
}

/// The confirmation of a named profile switch: what will be applied, what will be undone, what is
/// left out and why, and that everything can be undone from the history.
pub fn profile_confirm_rows(s: &AppState, plan: &crate::app::profiles::SwitchPlan) -> Vec<DiffRow> {
    let mut rows = Vec::new();
    for id in &plan.sets.apply {
        rows.push(diff_single_card(&TONES, title_of(s, id).to_string(), s.tr_x("ProfileWillApply", &[]), Tone::Success));
    }
    for (id, _) in &plan.sets.undo {
        rows.push(diff_single_card(&TONES, title_of(s, id).to_string(), s.tr_x("ProfileWillUndo", &[]), Tone::Warning));
    }
    if !plan.sets.keep.is_empty() {
        let head = s.tr_x("ProfileKeepCount", &[&plan.sets.keep.len().to_string()]);
        rows.push(diff_single_card(&TONES, head, titles(s, &plan.sets.keep), Tone::Success));
    }
    if let Some(m) = plan.mode {
        let head = s.tr_x("ThermalModesTitle", &[]);
        rows.push(diff_single_card(&TONES, head, s.tr_x("ProfileModeSwitched", &[&s.mode_choice_name(m)]), Tone::Success));
    }
    profile_note_rows(s, plan, &mut rows);
    rows
}

/// What a finished switch undid (the apply part is the batch's own rows).
pub fn profile_result_rows(s: &AppState, done: &crate::app::profiles::SwitchDone) -> Vec<DiffRow> {
    let mut rows = Vec::new();
    if let Some(e) = &done.error {
        let why = crate::core::status_i18n::localize_error_text(s.language, e);
        rows.push(diff_single_card(&TONES, done.plan.name.clone(), s.tr_x("ReportFailed", &[&why]), Tone::Danger));
    }
    for id in &done.undo.undone {
        rows.push(diff_single_card(&TONES, title_of(s, id).to_string(), s.tr_x("ProfileUndone", &[]), Tone::Success));
    }
    for id in &done.undo.gone {
        rows.push(diff_single_card(&TONES, title_of(s, id).to_string(), s.tr_x("ProfileUndoGone", &[]), Tone::Success));
    }
    for (id, why) in &done.undo.failed {
        let why = crate::core::status_i18n::localize_error_text(s.language, why);
        rows.push(diff_single_card(&TONES, title_of(s, id).to_string(), s.tr_x("ProfileUndoFailed", &[&why]), Tone::Danger));
    }
    profile_note_rows(s, &done.plan, &mut rows);
    rows
}

/// The preview of the first start: each action of the planned tweaks under the tweak's title,
/// with what Windows has now.
pub fn first_start_rows(s: &AppState) -> Vec<DiffRow> {
    let mut titles = Vec::new();
    let mut actions = Vec::new();
    for t in s.first_start_tweaks() {
        for a in &t.actions {
            titles.push(s.tweak_title(&t.id, &t.title).to_string());
            actions.push((a.clone(), false));
        }
    }
    let mut rows = rows_for(&actions, s);
    for (i, (row, title)) in rows.iter_mut().zip(titles).enumerate() {
        row.header = format!("{title}\n{}", row.header);
        if let Some(now) = s.first_start.now.get(i) {
            row.now = now.clone();
        }
    }
    rows
}

fn rows_for(pending: &[(TweakAction, bool)], s: &AppState) -> Vec<DiffRow> {
    let p = &TONES;
    let mut items: Vec<DiffRow> = Vec::new();

    {
        for (action, is_revert) in pending {
            let is_revert = *is_revert;
            let row_card = match action {
                TweakAction::RegistryDword {
                    hive,
                    path,
                    name,
                    default_value,
                    optimized_value,
                    absent_is_default,
                    ..
                } => {
                    let default = if *absent_is_default {
                        crate::core::tweak_i18n::localize_ledger_token(s.language, crate::executor::engine::ABSENT_SENTINEL)
                    } else {
                        default_value.to_string()
                    };
                    let (left, right) = directed_pair(
                        s,
                        TextKey::DiffDefaultLabel,
                        default,
                        TextKey::DiffTargetLabel,
                        optimized_value,
                        is_revert,
                    );
                    diff_pair_card(
                        p,
                        header_with_dir(
                            s,
                            format!("{}: {}\\{}\\{}", s.tr(TextKey::DiffActionRegDword), hive, path, name),
                            is_revert,
                        ),
                        left,
                        right,
                    )
                }
                TweakAction::RegistryString {
                    hive,
                    path,
                    name,
                    default_value,
                    optimized_value,
                    ..
                } => {
                    let (left, right) = directed_pair(
                        s,
                        TextKey::DiffDefaultLabel,
                        default_value,
                        TextKey::DiffTargetLabel,
                        optimized_value,
                        is_revert,
                    );
                    diff_pair_card(
                        p,
                        header_with_dir(
                            s,
                            format!(
                                "{}: {}\\{}\\{}",
                                s.tr(TextKey::DiffActionRegSz),
                                hive,
                                path,
                                if name.is_empty() {
                                    s.tr(TextKey::DiffDefaultValName)
                                } else {
                                    name
                                }
                            ),
                            is_revert,
                        ),
                        left,
                        right,
                    )
                }
                TweakAction::RegistryDelete { hive, path, name } => diff_single_card(
                    p,
                    header_with_dir(
                        s,
                        format!(
                            "{}: {}\\{}\\{}",
                            s.tr(TextKey::DiffActionRegDelete),
                            hive,
                            path,
                            if name.is_empty() {
                                s.tr(TextKey::DiffDefaultValName)
                            } else {
                                name
                            }
                        ),
                        is_revert,
                    ),
                    s.tr(TextKey::DiffActionRemoveVal).to_string(),
                    p.warning,
                ),
                TweakAction::RegistryDeleteTree { hive, path } => diff_single_card(
                    p,
                    header_with_dir(
                        s,
                        format!("{}: {}\\{}", s.tr(TextKey::DiffActionRegTreeDelete), hive, path),
                        is_revert,
                    ),
                    s.tr(TextKey::DiffActionRemoveTree).to_string(),
                    p.warning,
                ),
                TweakAction::RegistryBinaryBit {
                    hive,
                    path,
                    name,
                    byte_index,
                    bit_mask,
                    default_bits,
                    optimized_bits,
                    ..
                } => {
                    let (left, right) = directed_pair(
                        s,
                        TextKey::DiffDefaultLabel,
                        format!("0x{:02X}", default_bits & bit_mask),
                        TextKey::DiffTargetLabel,
                        format!("0x{:02X}", optimized_bits & bit_mask),
                        is_revert,
                    );
                    diff_pair_card(
                        p,
                        header_with_dir(
                            s,
                            format!(
                                "{}[{}] (0x{:02X}): {}\\{}\\{}",
                                s.tr(TextKey::DiffActionRegBinBit),
                                byte_index,
                                bit_mask,
                                hive,
                                path,
                                name
                            ),
                            is_revert,
                        ),
                        left,
                        right,
                    )
                }
                TweakAction::CompositeStringKey {
                    hive,
                    path,
                    name,
                    entry_key,
                    default_entry_value,
                    optimized_entry_value,
                    ..
                } => {
                    let (left, right) = directed_pair(
                        s,
                        TextKey::DiffDefaultLabel,
                        default_entry_value,
                        TextKey::DiffTargetLabel,
                        optimized_entry_value,
                        is_revert,
                    );
                    diff_pair_card(
                        p,
                        header_with_dir(
                            s,
                            format!(
                                "{}: {}\\{}\\{} [{}]",
                                s.tr(TextKey::DiffActionRegComposite),
                                hive,
                                path,
                                name,
                                entry_key
                            ),
                            is_revert,
                        ),
                        left,
                        right,
                    )
                }
                TweakAction::RegistryDynamicDword {
                    hive,
                    path,
                    name,
                    formula,
                    default_value,
                    ..
                } => {
                    let target = crate::scanner::resolve_dynamic_dword(&*s.backend, *formula);
                    let (left, right) = directed_pair(
                        s,
                        TextKey::DiffDefaultLabel,
                        default_value,
                        TextKey::DiffTargetLabel,
                        target,
                        is_revert,
                    );
                    diff_pair_card(
                        p,
                        header_with_dir(
                            s,
                            format!(
                                "{}: {}\\{}\\{}",
                                s.tr(TextKey::DiffActionRegDynamic),
                                hive,
                                path,
                                name
                            ),
                            is_revert,
                        ),
                        left,
                        right,
                    )
                }
                TweakAction::PowerCfgSetting {
                    subgroup_guid,
                    setting_guid,
                    default_ac,
                    default_dc,
                    optimized_ac,
                    optimized_dc,
                    ..
                } => {
                    let (left, right) = directed_pair(
                        s,
                        TextKey::DiffDefaultLabel,
                        format!("AC/DC {}/{}", default_ac, default_dc),
                        TextKey::DiffTargetLabel,
                        format!("AC/DC {}/{}", optimized_ac, optimized_dc),
                        is_revert,
                    );
                    diff_pair_card(
                        p,
                        header_with_dir(
                            s,
                            format!(
                                "{}: {}\\{}",
                                s.tr(TextKey::DiffActionPowerCfg),
                                subgroup_guid,
                                setting_guid
                            ),
                            is_revert,
                        ),
                        left,
                        right,
                    )
                }
                TweakAction::ServiceState {
                    service_name,
                    default_start_type,
                    target_start_type,
                } => {
                    let (left, right) = directed_pair(
                        s,
                        TextKey::DiffStartLabel,
                        default_start_type,
                        TextKey::DiffTargetLabel,
                        target_start_type,
                        is_revert,
                    );
                    diff_pair_card(
                        p,
                        header_with_dir(
                            s,
                            format!("{}: {}", s.tr(TextKey::DiffActionService), service_name),
                            is_revert,
                        ),
                        left,
                        right,
                    )
                }
                TweakAction::ScheduledTask { task_path, enable } => {
                    let effective_enable = if is_revert { !*enable } else { *enable };
                    diff_single_card(
                        p,
                        header_with_dir(
                            s,
                            format!("{}: {}", s.tr(TextKey::DiffActionTask), task_path),
                            is_revert,
                        ),
                        if effective_enable {
                            s.tr(TextKey::DiffStateEnable)
                        } else {
                            s.tr(TextKey::DiffStateDisable)
                        }
                        .to_string(),
                        if effective_enable { p.success } else { p.warning },
                    )
                }
                TweakAction::AppXPackage { package_family } => diff_single_card(
                    p,
                    header_with_dir(
                        s,
                        format!("{}: {}", s.tr(TextKey::DiffActionAppx), package_family),
                        is_revert,
                    ),
                    s.tr(TextKey::DiffActionRemovePkg).to_string(),
                    p.danger,
                ),
                TweakAction::WindowsFeature {
                    feature_name,
                    kind: _,
                    enable,
                } => {
                    let effective_enable = if is_revert { !*enable } else { *enable };
                    diff_single_card(
                        p,
                        header_with_dir(
                            s,
                            format!("{}: {}", s.tr(TextKey::DiffActionWinFeature), feature_name),
                            is_revert,
                        ),
                        if effective_enable {
                            s.tr(TextKey::DiffActionEnable)
                        } else {
                            s.tr(TextKey::DiffActionDisable)
                        }
                        .to_string(),
                        if effective_enable { p.success } else { p.warning },
                    )
                }
            };
            items.push(row_card);
        }
    }

    items
}
