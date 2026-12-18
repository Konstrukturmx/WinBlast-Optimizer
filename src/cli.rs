//! Command line of `winblast0.exe` (2.0 M3): `winblast0 cli <command>`.
//!
//! The logic is one function, [`run`], that takes the arguments, a backend, the ledger path and
//! two writers and returns the exit code, so every command can be tested against `SandboxEnv`.
//! `main.rs` only routes to it with `RealBackend`. All texts come from the language files
//! (`[extra]`, keys `Cli...`); `--json` output uses ids and English names only.
//!
//! Exit codes: [`EXIT_OK`], [`EXIT_FAILED`] (a tweak failed, the others still ran),
//! [`EXIT_USAGE`], [`EXIT_NEEDS_ADMIN`].

use std::io::Write;
use std::path::Path;

use serde_json::{json, Value};

use crate::backend::SystemBackend;
use crate::backup::state_ledger::{LedgerEntry, Readback, StateLedger};
use crate::core::extra_i18n::trf;
use crate::core::i18n::Language;
use crate::core::risk::{
    display_reg_value_name, load_embedded_rules, PowerTargetScope, SecurityImpact, TweakAction, TweakDefinition,
};
use crate::core::status_i18n::{localize_error_text, localize_scan_detail, localize_service_start_mode};
use crate::executor::engine::{apply_batch_with, undo_tweak_with, TweakOutcome};
use crate::scanner::{evaluate_action_with, run_full_scan_with, ScanResult, TweakState};

/// Everything worked.
pub const EXIT_OK: i32 = 0;
/// At least one tweak failed (the others still ran).
pub const EXIT_FAILED: i32 = 1;
/// Wrong command, option or argument.
pub const EXIT_USAGE: i32 = 2;
/// The command changes Windows and the program does not run as administrator.
pub const EXIT_NEEDS_ADMIN: i32 = 3;

/// The word that routes `winblast0.exe` to the command line (`winblast0 cli ...`).
pub const CLI_ARG: &str = "cli";

/// True when the program was started as `winblast0 cli ...`.
pub fn is_cli_invocation(args: &[String]) -> bool {
    args.first().is_some_and(|a| a == CLI_ARG)
}

/// Writers and language of one run.
struct Ctx<'a> {
    lang: Language,
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
}

impl Ctx<'_> {
    fn t(&self, key: &str, args: &[&str]) -> String {
        trf(self.lang, key, args)
    }

    fn say(&mut self, text: &str) {
        let _ = writeln!(self.out, "{text}");
    }

    fn warn(&mut self, text: &str) {
        let _ = writeln!(self.err, "{text}");
    }

    /// Localized title of a tweak, English when the language has none.
    fn title(&self, tweak: &TweakDefinition) -> String {
        crate::core::tweak_i18n::localize_tweak(self.lang, &tweak.id)
            .map_or_else(|| tweak.title.clone(), |t| t.title.to_string())
    }
}

/// Run `winblast0 cli <args...>` (`args` are the words after `cli`) and return the exit code.
pub fn run(
    args: &[String],
    backend: &dyn SystemBackend,
    ledger_path: &Path,
    lang: Language,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut cx = Ctx { lang, out, err };
    let Some(command) = args.first().map(String::as_str) else {
        return usage_error(&mut cx, None);
    };
    let rest = &args[1..];
    if rest.iter().any(|a| a == "--help" || a == "-h") || matches!(command, "help" | "--help" | "-h") {
        let text = cx.t("CliUsage", &[]);
        cx.say(&text);
        return EXIT_OK;
    }
    let tweaks = load_embedded_rules();
    match command {
        "scan" => cmd_scan(&mut cx, rest, backend, &tweaks),
        "apply" => cmd_apply(&mut cx, rest, backend, ledger_path, &tweaks),
        "undo" => cmd_undo(&mut cx, rest, backend, ledger_path, &tweaks),
        "export" => cmd_export(&mut cx, rest, backend, ledger_path, &tweaks),
        other => {
            let msg = cx.t("CliUnknownCommand", &[other]);
            usage_error(&mut cx, Some(msg))
        }
    }
}

/// Print `problem` (if any) and the usage text to the error stream.
fn usage_error(cx: &mut Ctx<'_>, problem: Option<String>) -> i32 {
    if let Some(p) = problem {
        cx.warn(&p);
        cx.warn("");
    }
    let text = cx.t("CliUsage", &[]);
    cx.warn(&text);
    EXIT_USAGE
}

/// Words of one command: the flags it knows and the other words.
struct Parsed {
    flags: Vec<String>,
    words: Vec<String>,
}

impl Parsed {
    fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|f| f == flag)
    }
}

/// Split `args` into flags (`--x`) and words; a word starting with `-` that is not in `allowed`
/// is returned as the error.
fn parse(args: &[String], allowed: &[&str]) -> Result<Parsed, String> {
    let mut p = Parsed { flags: Vec::new(), words: Vec::new() };
    for a in args {
        if a.starts_with('-') {
            if !allowed.contains(&a.as_str()) {
                return Err(a.clone());
            }
            p.flags.push(a.clone());
        } else {
            p.words.push(a.clone());
        }
    }
    Ok(p)
}

/// `Parsed` or the usage error for an unknown option.
fn parse_or_usage(cx: &mut Ctx<'_>, args: &[String], allowed: &[&str]) -> Result<Parsed, i32> {
    parse(args, allowed).map_err(|bad| {
        let msg = cx.t("CliUnknownOption", &[&bad]);
        usage_error(cx, Some(msg))
    })
}

/// The administrator check of commands that change Windows. Nothing starts a UAC prompt.
fn require_admin(cx: &mut Ctx<'_>, backend: &dyn SystemBackend) -> Result<(), i32> {
    if backend.is_elevated() {
        return Ok(());
    }
    let msg = cx.t("CliNeedsAdmin", &[]);
    cx.warn(&msg);
    Err(EXIT_NEEDS_ADMIN)
}

/// Windows build and edition for the scan.
fn os_of(cx: &mut Ctx<'_>, backend: &dyn SystemBackend) -> Result<(u32, String), i32> {
    match backend.detect_os() {
        Ok(os) => Ok((os.build_number, os.edition)),
        Err(e) => {
            let msg = cx.t("CliNoWindowsVersion", &[&e.to_string()]);
            cx.warn(&msg);
            Err(EXIT_FAILED)
        }
    }
}

fn state_json(s: &TweakState) -> &'static str {
    match s {
        TweakState::AlreadyOptimized => "applied",
        TweakState::NotOptimized => "not_applied",
        TweakState::PartiallyOptimized => "partial",
        TweakState::NotApplicable => "not_applicable",
    }
}

fn state_key(s: &TweakState) -> &'static str {
    match s {
        TweakState::AlreadyOptimized => "CliStateApplied",
        TweakState::NotOptimized => "CliStateNotApplied",
        TweakState::PartiallyOptimized => "CliStatePartial",
        TweakState::NotApplicable => "CliStateNotApplicable",
    }
}

fn risk_json(r: &ScanResult) -> String {
    format!("{:?}", r.risk.stability_risk)
}

fn risk_key(r: &ScanResult) -> String {
    format!("CliRisk{:?}", r.risk.stability_risk)
}

fn is_expert(r: &ScanResult) -> bool {
    r.risk.security == SecurityImpact::Weakens
}

/// `scan [--json]`
fn cmd_scan(cx: &mut Ctx<'_>, args: &[String], backend: &dyn SystemBackend, tweaks: &[TweakDefinition]) -> i32 {
    let p = match parse_or_usage(cx, args, &["--json"]) {
        Ok(p) => p,
        Err(code) => return code,
    };
    if !p.words.is_empty() {
        let msg = cx.t("CliUnknownOption", &[&p.words[0]]);
        return usage_error(cx, Some(msg));
    }
    let (build, edition) = match os_of(cx, backend) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let results = run_full_scan_with(backend, tweaks, build, &edition);
    if p.has("--json") {
        let text = serde_json::to_string_pretty(&scan_json(&results)).unwrap_or_default();
        cx.say(&text);
        return EXIT_OK;
    }
    let count = |s: TweakState| results.iter().filter(|r| r.current_state == s).count();
    let header = cx.t(
        "CliScanSummary",
        &[
            &results.len().to_string(),
            &count(TweakState::AlreadyOptimized).to_string(),
            &count(TweakState::PartiallyOptimized).to_string(),
            &count(TweakState::NotOptimized).to_string(),
            &count(TweakState::NotApplicable).to_string(),
        ],
    );
    cx.say(&header);
    let width = results.iter().map(|r| r.tweak_id.chars().count()).max().unwrap_or(0);
    for r in &results {
        let pad = " ".repeat(width - r.tweak_id.chars().count());
        let mut risk = cx.t(&risk_key(r), &[]);
        if is_expert(r) {
            risk = format!("{risk}, {}", cx.t("CliExpertTag", &[]));
        }
        let state = cx.t(state_key(&r.current_state), &[]);
        cx.say(&format!("{}{pad}  {state}  [{risk}]", r.tweak_id));
    }
    EXIT_OK
}

/// The scan as a JSON array: ids and English names only.
fn scan_json(results: &[ScanResult]) -> Value {
    Value::Array(
        results
            .iter()
            .map(|r| {
                json!({
                    "id": r.tweak_id,
                    "title": r.title,
                    "category": r.category,
                    "state": state_json(&r.current_state),
                    "risk": risk_json(r),
                    "expert": is_expert(r),
                    "detail": r.status_detail,
                })
            })
            .collect(),
    )
}

/// Words of the command line without repeats, in order.
fn unique(words: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    words.iter().filter(|w| seen.insert((*w).clone())).cloned().collect()
}

/// `apply <id>... [--dry-run] [--expert]`
fn cmd_apply(
    cx: &mut Ctx<'_>,
    args: &[String],
    backend: &dyn SystemBackend,
    ledger_path: &Path,
    tweaks: &[TweakDefinition],
) -> i32 {
    let p = match parse_or_usage(cx, args, &["--dry-run", "--expert"]) {
        Ok(p) => p,
        Err(code) => return code,
    };
    if p.words.is_empty() {
        let msg = cx.t("CliMissingIds", &[]);
        return usage_error(cx, Some(msg));
    }
    let dry = p.has("--dry-run");
    if !dry {
        if let Err(code) = require_admin(cx, backend) {
            return code;
        }
    }
    let by_id = |id: &str| tweaks.iter().find(|t| t.id == id);
    let mut failed = 0usize;
    // Ids that go to the engine; the others are refused here with their reason.
    let mut go: Vec<String> = Vec::new();
    for id in unique(&p.words) {
        match by_id(&id) {
            None => {
                let msg = cx.t("CliFailed", &[&id, &cx.t("CliNotInCatalog", &[])]);
                cx.warn(&msg);
                failed += 1;
            }
            Some(t) if t.is_expert() && !p.has("--expert") => {
                let msg = cx.t("CliRefusedExpert", &[&id]);
                cx.warn(&msg);
                failed += 1;
            }
            Some(_) => go.push(id),
        }
    }
    if dry {
        return dry_run_apply(cx, backend, tweaks, &go, failed);
    }
    if go.is_empty() {
        return EXIT_FAILED;
    }
    let ledger = match StateLedger::new(ledger_path) {
        Ok(l) => l,
        Err(e) => {
            let msg = cx.t("CliLedgerFailed", &[&e.to_string()]);
            cx.warn(&msg);
            return EXIT_FAILED;
        }
    };
    let report = apply_batch_with(&go, tweaks, &ledger, backend);
    let (mut applied, mut unchanged) = (0usize, 0usize);
    for (id, outcome) in &report.results {
        match outcome {
            TweakOutcome::Applied { actions, verified: true } => {
                applied += 1;
                let msg = cx.t("CliApplied", &[id, &actions.to_string()]);
                cx.say(&msg);
            }
            TweakOutcome::Applied { verified: false, .. } => {
                failed += 1;
                let msg = cx.t("CliUnconfirmed", &[id]);
                cx.warn(&msg);
            }
            TweakOutcome::Unchanged => {
                unchanged += 1;
                let msg = cx.t("CliUnchanged", &[id]);
                cx.say(&msg);
            }
            TweakOutcome::Conflict => {
                failed += 1;
                let msg = cx.t("CliConflict", &[id]);
                cx.warn(&msg);
            }
            TweakOutcome::Failed(why) => {
                failed += 1;
                let msg = cx.t("CliFailed", &[id, &localize_error_text(cx.lang, why)]);
                cx.warn(&msg);
            }
        }
    }
    let summary = cx.t("CliApplySummary", &[&applied.to_string(), &unchanged.to_string(), &failed.to_string()]);
    cx.say(&summary);
    if applied > 0 {
        let msg = cx.t("CliBatch", &[&report.batch_id]);
        cx.say(&msg);
    }
    live_refresh(cx, backend, tweaks, &go);
    if failed > 0 {
        EXIT_FAILED
    } else {
        EXIT_OK
    }
}

/// After a change: bring it into effect where Windows allows it, and say what still needs a
/// restart (the same live steps the window runs).
fn live_refresh(cx: &mut Ctx<'_>, backend: &dyn SystemBackend, tweaks: &[TweakDefinition], ids: &[String]) {
    let changed: Vec<&TweakDefinition> = tweaks.iter().filter(|t| ids.contains(&t.id)).collect();
    let outcome = crate::executor::live_effect::refresh(&changed, backend);
    if !outcome.pending.is_empty() {
        let msg = cx.t("CliNeedsRestart", &[&outcome.pending.join(", ")]);
        cx.say(&msg);
    }
    if outcome.explorer {
        let msg = cx.t("CliExplorerRestart", &[]);
        cx.say(&msg);
    }
}

/// `apply --dry-run`: for every action the value now and the value it would set. Changes nothing.
fn dry_run_apply(
    cx: &mut Ctx<'_>,
    backend: &dyn SystemBackend,
    tweaks: &[TweakDefinition],
    ids: &[String],
    failed: usize,
) -> i32 {
    let (build, edition) = match os_of(cx, backend) {
        Ok(v) => v,
        Err(code) => return code,
    };
    for id in ids {
        let Some(tweak) = tweaks.iter().find(|t| &t.id == id) else { continue };
        let title = cx.title(tweak);
        cx.say(&format!("{id}  {title}"));
        let scan = crate::scanner::scan_single_tweak_with(backend, tweak, build, &edition);
        if scan.current_state == TweakState::NotApplicable {
            let why = localize_scan_detail(cx.lang, scan.detail_kind.as_ref(), &scan.status_detail);
            let msg = cx.t("CliPreviewNotApplicable", &[&why]);
            cx.say(&msg);
            continue;
        }
        for action in &tweak.actions {
            let (kind_key, target, new_text) = describe_action(cx, backend, action);
            let now = evaluate_action_with(backend, action, tweak.gpu_vendor.as_deref());
            let now_text = localize_scan_detail(cx.lang, Some(&now.kind), &now.detail);
            let kind = cx.t(kind_key, &[]);
            let mut row = cx.t("CliPreviewRow", &[&kind, &target, &now_text, &new_text]);
            if now.at_target == Some(true) {
                row = format!("{row} ({})", cx.t("CliPreviewSame", &[]));
            }
            cx.say(&row);
        }
    }
    let note = cx.t("CliDryRunNote", &[]);
    cx.say(&note);
    if failed > 0 {
        EXIT_FAILED
    } else {
        EXIT_OK
    }
}

fn reg_target(hive: &str, path: &str, name: &str) -> String {
    format!("{hive}\\{path}\\{}", display_reg_value_name(name))
}

/// Kind key, target and the value the action sets, as text for a preview.
fn describe_action(cx: &Ctx<'_>, backend: &dyn SystemBackend, action: &TweakAction) -> (&'static str, String, String) {
    let on_off = |on: bool| cx.t(if on { "CliEnabled" } else { "CliDisabled" }, &[]);
    let value_or_remove = |v: &str| if v == "__ABSENT__" { cx.t("CliRemoveValue", &[]) } else { v.to_string() };
    match action {
        TweakAction::RegistryDword { hive, path, name, optimized_value, .. } => {
            ("CliKindRegistry", reg_target(hive, path, name), optimized_value.to_string())
        }
        TweakAction::RegistryString { hive, path, name, optimized_value, .. } => {
            ("CliKindRegistry", reg_target(hive, path, name), value_or_remove(optimized_value))
        }
        TweakAction::RegistryDelete { hive, path, name } => {
            ("CliKindRegistry", reg_target(hive, path, name), cx.t("CliRemoveValue", &[]))
        }
        TweakAction::RegistryDeleteTree { hive, path } => {
            ("CliKindRegistry", format!("{hive}\\{path}"), cx.t("CliRemoveKey", &[]))
        }
        TweakAction::RegistryBinaryBit { hive, path, name, byte_index, bit_mask, optimized_bits, .. } => (
            "CliKindRegistry",
            reg_target(hive, path, name),
            format!("[{byte_index}] & 0x{bit_mask:02X} = 0x{:02X}", optimized_bits & bit_mask),
        ),
        TweakAction::CompositeStringKey { hive, path, name, entry_key, optimized_entry_value, .. } => (
            "CliKindRegistry",
            format!("{} [{entry_key}]", reg_target(hive, path, name)),
            value_or_remove(optimized_entry_value),
        ),
        TweakAction::RegistryDynamicDword { hive, path, name, formula, .. } => (
            "CliKindRegistry",
            reg_target(hive, path, name),
            crate::scanner::resolve_dynamic_dword(backend, *formula).to_string(),
        ),
        TweakAction::PowerCfgSetting { subgroup_guid, setting_guid, optimized_ac, optimized_dc, scope, .. } => {
            let value = match scope {
                PowerTargetScope::AcOnly => format!("AC {optimized_ac}"),
                PowerTargetScope::DcOnly => format!("DC {optimized_dc}"),
                PowerTargetScope::AcAndDc => format!("AC {optimized_ac} / DC {optimized_dc}"),
            };
            ("CliKindPower", format!("{subgroup_guid}\\{setting_guid}"), value)
        }
        TweakAction::ServiceState { service_name, target_start_type, .. } => (
            "CliKindService",
            service_name.clone(),
            format!("{} ({target_start_type})", localize_service_start_mode(cx.lang, *target_start_type)),
        ),
        TweakAction::ScheduledTask { task_path, enable } => ("CliKindTask", task_path.clone(), on_off(*enable)),
        TweakAction::AppXPackage { package_family } => {
            ("CliKindPackage", package_family.clone(), cx.t("CliRemovePackage", &[]))
        }
        TweakAction::WindowsFeature { feature_name, enable, .. } => {
            ("CliKindFeature", feature_name.clone(), on_off(*enable))
        }
    }
}

/// Rows of the history that undoing `id` would restore: ids of entries not rolled back, newest first.
fn undoable_rows(ledger: &StateLedger, id: &str) -> Vec<LedgerEntry> {
    let mut rows = Vec::new();
    let _ = ledger.for_each_history_by_tweak(id, |view| {
        if !view.rolled_back && view.is_reversible() {
            rows.push(view.to_owned());
        }
        true
    });
    rows.sort_by_key(|e| std::cmp::Reverse(e.id));
    rows
}

/// The ledger when its file exists (a read-only command never creates one).
fn open_existing_ledger(path: &Path) -> Result<Option<StateLedger>, String> {
    if !path.exists() {
        return Ok(None);
    }
    StateLedger::new(path).map(Some).map_err(|e| e.to_string())
}

/// `undo <id>... | --all [--dry-run]`
fn cmd_undo(
    cx: &mut Ctx<'_>,
    args: &[String],
    backend: &dyn SystemBackend,
    ledger_path: &Path,
    tweaks: &[TweakDefinition],
) -> i32 {
    let p = match parse_or_usage(cx, args, &["--all", "--dry-run"]) {
        Ok(p) => p,
        Err(code) => return code,
    };
    let all = p.has("--all");
    if all == !p.words.is_empty() {
        // Both an id list and --all, or neither.
        let msg = cx.t("CliUndoNeedsIdsOrAll", &[]);
        return usage_error(cx, Some(msg));
    }
    let dry = p.has("--dry-run");
    if !dry {
        if let Err(code) = require_admin(cx, backend) {
            return code;
        }
    }
    let opened = if dry {
        open_existing_ledger(ledger_path)
    } else {
        StateLedger::new(ledger_path).map(Some).map_err(|e| e.to_string())
    };
    let ledger = match opened {
        Ok(l) => l,
        Err(e) => {
            let msg = cx.t("CliLedgerFailed", &[&e]);
            cx.warn(&msg);
            return EXIT_FAILED;
        }
    };
    let in_catalog = |id: &str| tweaks.iter().any(|t| t.id == id);
    let mut failed = 0usize;

    // The tweaks to undo, newest change first, so a later change never blocks an earlier one.
    let mut ids: Vec<String> = Vec::new();
    if all {
        if let Some(l) = &ledger {
            let mut newest: Vec<(i64, String)> = Vec::new();
            for e in l.get_history().unwrap_or_default() {
                if !e.rolled_back && e.is_reversible() && in_catalog(&e.tweak_id) && !newest.iter().any(|(_, i)| *i == e.tweak_id) {
                    newest.push((e.id, e.tweak_id.clone()));
                }
            }
            newest.sort_by_key(|(id, _)| std::cmp::Reverse(*id));
            ids = newest.into_iter().map(|(_, i)| i).collect();
        }
        if ids.is_empty() {
            let msg = cx.t("CliNothingToUndoAll", &[]);
            cx.say(&msg);
            return EXIT_OK;
        }
    } else {
        let mut asked = unique(&p.words);
        for id in &asked {
            if !in_catalog(id) {
                let msg = cx.t("CliFailed", &[id, &cx.t("CliNotInCatalog", &[])]);
                cx.warn(&msg);
                failed += 1;
            }
        }
        asked.retain(|id| in_catalog(id));
        let newest = |id: &String| ledger.as_ref().and_then(|l| undoable_rows(l, id).first().map(|e| e.id)).unwrap_or(0);
        asked.sort_by_key(|id| std::cmp::Reverse(newest(id)));
        ids = asked;
    }

    let (mut undone, mut nothing) = (0usize, 0usize);
    for id in &ids {
        let rows = ledger.as_ref().map(|l| undoable_rows(l, id)).unwrap_or_default();
        if dry {
            if rows.is_empty() {
                nothing += 1;
                let msg = cx.t("CliNothingToUndo", &[id]);
                cx.say(&msg);
            } else {
                let msg = cx.t("CliUndoPlan", &[id, &rows.len().to_string()]);
                cx.say(&msg);
                for r in &rows {
                    let msg = cx.t("CliUndoPlanRow", &[&r.id.to_string(), &r.action_type]);
                    cx.say(&msg);
                }
            }
            continue;
        }
        let Some(l) = &ledger else { continue };
        match undo_tweak_with(id, l, backend) {
            Ok(Some(n)) => {
                undone += 1;
                let msg = cx.t("CliUndone", &[id, &n.to_string()]);
                cx.say(&msg);
            }
            Ok(None) => {
                nothing += 1;
                let msg = cx.t("CliNothingToUndo", &[id]);
                cx.say(&msg);
            }
            Err(e) => {
                failed += 1;
                let msg = cx.t("CliFailed", &[id, &crate::core::wintune_i18n::error_text(&e, cx.lang)]);
                cx.warn(&msg);
            }
        }
    }
    if dry {
        let note = cx.t("CliDryRunNote", &[]);
        cx.say(&note);
    } else {
        let summary = cx.t("CliUndoSummary", &[&undone.to_string(), &nothing.to_string(), &failed.to_string()]);
        cx.say(&summary);
        live_refresh(cx, backend, tweaks, &ids);
    }
    if failed > 0 {
        EXIT_FAILED
    } else {
        EXIT_OK
    }
}

fn readback_json(r: &Option<Readback>) -> (Value, Value) {
    match r {
        None => (Value::Null, Value::Null),
        Some(Readback::Matches) => (json!("matches"), Value::Null),
        Some(Readback::Differs(found)) => (json!("differs"), json!(found)),
    }
}

/// The undo history as JSON rows, oldest first, with the 2.0 facts of each row.
fn history_json(ledger: &StateLedger) -> Result<Value, String> {
    let mut rows = ledger.get_history().map_err(|e| e.to_string())?;
    rows.reverse();
    let mut out = Vec::with_capacity(rows.len());
    for e in &rows {
        let meta = ledger.entry_meta(e.id).map_err(|e| e.to_string())?.unwrap_or_default();
        let (readback, readback_found) = readback_json(&meta.readback);
        out.push(json!({
            "id": e.id,
            "tweak_id": e.tweak_id,
            "action": e.action_type,
            "original_value": e.original_value,
            "new_value": e.new_value,
            "timestamp": e.timestamp.to_rfc3339(),
            "rolled_back": e.rolled_back,
            "reversible": e.is_reversible(),
            "windows_build": meta.windows_build,
            "catalog_version": meta.catalog_version,
            "batch_id": meta.batch_id,
            "readback": readback,
            "readback_found": readback_found,
        }));
    }
    Ok(Value::Array(out))
}

/// `export --json [<file>]`
fn cmd_export(
    cx: &mut Ctx<'_>,
    args: &[String],
    backend: &dyn SystemBackend,
    ledger_path: &Path,
    tweaks: &[TweakDefinition],
) -> i32 {
    let p = match parse_or_usage(cx, args, &["--json"]) {
        Ok(p) => p,
        Err(code) => return code,
    };
    if !p.has("--json") {
        let msg = cx.t("CliExportNeedsJson", &[]);
        return usage_error(cx, Some(msg));
    }
    if p.words.len() > 1 {
        let msg = cx.t("CliUnknownOption", &[&p.words[1]]);
        return usage_error(cx, Some(msg));
    }
    let (build, edition) = match os_of(cx, backend) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let scan = run_full_scan_with(backend, tweaks, build, &edition);
    let history = match open_existing_ledger(ledger_path).and_then(|l| l.map_or(Ok(Value::Array(Vec::new())), |l| history_json(&l))) {
        Ok(h) => h,
        Err(e) => {
            let msg = cx.t("CliLedgerFailed", &[&e]);
            cx.warn(&msg);
            return EXIT_FAILED;
        }
    };
    let doc = json!({
        "program_version": env!("CARGO_PKG_VERSION"),
        "catalog_version": crate::core::risk::catalog_version(),
        "windows_build": build,
        "windows_edition": edition,
        "scan": scan_json(&scan),
        "history": history,
    });
    let text = serde_json::to_string_pretty(&doc).unwrap_or_default();
    match p.words.first() {
        None => {
            cx.say(&text);
            EXIT_OK
        }
        Some(file) => match std::fs::write(file, text.as_bytes()) {
            Ok(()) => {
                let msg = cx.t("CliExportWritten", &[file]);
                cx.say(&msg);
                EXIT_OK
            }
            Err(e) => {
                let msg = cx.t("CliExportFailed", &[file, &e.to_string()]);
                cx.warn(&msg);
                EXIT_FAILED
            }
        },
    }
}
