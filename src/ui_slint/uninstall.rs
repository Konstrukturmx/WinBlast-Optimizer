//! `winblast0.exe uninstall`: started by Windows' list of installed apps (the uninstall entry's
//! `UninstallString`) or by the Uninstall button in Settings. No main window: a few Windows dialogs
//! ask first, then [`crate::tools::installer::run_uninstall`] does the work. `uninstall /quiet`
//! (`QuietUninstallString`) asks nothing, keeps the changes and the undo history.

use crate::backend::{RealBackend, SystemBackend};
use crate::core::extra_i18n::trf;
use crate::core::i18n::Language;
use crate::tools::installer::{self, Answer, InstallLayout, Question, UninstallOutcome, UninstallReport};

/// Exit code of a cancelled uninstall (Windows Installer's ERROR_INSTALL_USEREXIT).
const CANCELLED: i32 = 1602;

/// Started as `winblast0.exe uninstall …`.
pub fn requested() -> bool {
    std::env::args().nth(1).is_some_and(|a| a.eq_ignore_ascii_case(installer::UNINSTALL_ARG))
}

fn quiet() -> bool {
    std::env::args().skip(2).any(|a| a.eq_ignore_ascii_case(installer::QUIET_ARG) || a.eq_ignore_ascii_case("--quiet"))
}

fn language() -> Language {
    crate::core::settings::UserSettings::load().language
}

/// Another WinBlast0 holds the single-instance lock: it has to be closed first.
pub fn already_running() {
    if !quiet() {
        let lang = language();
        show(lang, &trf(lang, "UninstallRunning", &[]), Kind::Info);
    }
}

/// Run the uninstall; returns the process exit code.
pub fn run() -> i32 {
    let lang = language();
    let quiet = quiet();
    let backend = RealBackend;
    if !backend.is_elevated() {
        if !quiet {
            show(lang, &trf(lang, "UninstallNeedsAdmin", &[]), Kind::Error);
        }
        return 1;
    }
    let Some(layout) = backend.install_layout() else {
        if !quiet {
            let why = "the Program Files or Start menu folder could not be located";
            show(lang, &trf(lang, "UninstallFailed", &[why]), Kind::Error);
        }
        return 1;
    };
    let ledger_path = backend.default_ledger_path();
    let mut ask = |q: &Question| ask_box(lang, &question_text(lang, q, &layout), q);
    match installer::run_uninstall(&backend, &layout, &ledger_path, quiet, &mut ask) {
        Ok(UninstallOutcome::Cancelled) => {
            tracing::info!("uninstall cancelled");
            CANCELLED
        }
        Ok(UninstallOutcome::Done { report, undone }) => {
            tracing::info!("uninstalled: {report:?}, undone first: {undone:?}");
            if !quiet {
                let kind = if report.problems.is_empty() { Kind::Info } else { Kind::Error };
                show(lang, &result_text(lang, &report, undone, &layout), kind);
            }
            i32::from(!report.problems.is_empty())
        }
        Err(e) => {
            tracing::warn!("uninstall failed: {e}");
            if !quiet {
                show(lang, &trf(lang, "UninstallFailed", &[&e.to_string()]), Kind::Error);
            }
            1
        }
    }
}

/// The text of a question, with the folders and numbers filled in.
pub fn question_text(lang: Language, q: &Question, layout: &InstallLayout) -> String {
    let cannot = |n: usize| if n > 0 { format!("\n\n{}", trf(lang, "UninstallCannotUndo", &[&n.to_string()])) } else { String::new() };
    match q {
        Question::Remove(s) => {
            let mut t = trf(lang, "UninstallConfirm", &[&layout.dir().display().to_string()]);
            // With changes it can undo, the next question names these too.
            if s.can_undo == 0 {
                t.push_str(&cannot(s.cannot_undo));
            }
            t
        }
        Question::UndoFirst(s) => trf(lang, "UninstallUndoAsk", &[&s.can_undo.to_string()]) + &cannot(s.cannot_undo),
        Question::RemoveAfterFailedUndo { done, error } => trf(lang, "UninstallUndoFailed", &[&done.to_string(), error]),
        Question::KeepData { open } => {
            let mut folders = vec![layout.data_dir.display().to_string()];
            folders.extend(layout.settings_dir.as_ref().map(|d| d.display().to_string()));
            let mut t = trf(lang, "UninstallKeepData", &[&folders.join("\n")]);
            if *open > 0 {
                t.push_str("\n\n");
                t.push_str(&trf(lang, "UninstallKeepDataOpen", &[&open.to_string()]));
            }
            t
        }
    }
}

/// What the uninstall did, for the last dialog.
pub fn result_text(lang: Language, report: &UninstallReport, undone: Option<usize>, layout: &InstallLayout) -> String {
    let mut lines = vec![trf(lang, "UninstallDone", &[])];
    if let Some(n) = undone.filter(|n| *n > 0) {
        lines.push(trf(lang, "UninstallUndone", &[&n.to_string()]));
    }
    if report.needs_restart() {
        lines.push(trf(lang, "UninstallAtRestart", &[]));
    }
    if report.parked() > 0 {
        lines.push(trf(lang, "UninstallParked", &[&report.parked().to_string(), &layout.park.display().to_string()]));
    }
    if !report.problems.is_empty() {
        lines.push(trf(lang, "UninstallProblems", &[&report.problems.join("\n")]));
    }
    lines.join("\n\n")
}

#[derive(Clone, Copy)]
enum Kind {
    Info,
    Error,
}

#[cfg(windows)]
fn ask_box(lang: Language, text: &str, q: &Question) -> Answer {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let style = match q {
        // Removing is what the user asked for, but it is not undone by a stray Enter.
        Question::Remove(_) => MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        Question::UndoFirst(_) => MB_YESNOCANCEL | MB_ICONQUESTION | MB_DEFBUTTON2,
        Question::RemoveAfterFailedUndo { .. } => MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        // Keeping the history is the default.
        Question::KeepData { .. } => MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON1,
    };
    match message_box(lang, text, style) {
        IDYES => Answer::Yes,
        IDNO => Answer::No,
        _ => Answer::Cancel,
    }
}

#[cfg(not(windows))]
fn ask_box(_lang: Language, _text: &str, _q: &Question) -> Answer {
    Answer::Cancel
}

#[cfg(windows)]
fn show(lang: Language, text: &str, kind: Kind) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_ICONINFORMATION, MB_OK};
    let icon = match kind {
        Kind::Info => MB_ICONINFORMATION,
        Kind::Error => MB_ICONERROR,
    };
    message_box(lang, text, MB_OK | icon);
}

#[cfg(not(windows))]
fn show(_lang: Language, text: &str, _kind: Kind) {
    tracing::info!("{text}");
}

#[cfg(windows)]
fn message_box(
    lang: Language,
    text: &str,
    style: windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE,
) -> windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_RESULT {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_SETFOREGROUND, MB_TOPMOST};
    let title = trf(lang, "UninstallTitle", &[]);
    // SAFETY: both strings outlive the call; no owner window (this process has none).
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(title.as_str()), style | MB_TOPMOST | MB_SETFOREGROUND) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::install::Removal;
    use crate::tools::installer::UndoSummary;
    use std::path::PathBuf;

    fn layout() -> InstallLayout {
        InstallLayout {
            exe: PathBuf::from(r"C:\Program Files\WinBlast0\winblast0.exe"),
            shortcut: PathBuf::from(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\WinBlast Optimizer.lnk"),
            data_dir: PathBuf::from(r"C:\ProgramData\WinBlast0"),
            settings_dir: Some(PathBuf::from(r"C:\Users\x\AppData\Local\WinBlast0")),
            park: PathBuf::from(r"C:\Users\x\AppData\Local\Temp"),
        }
    }

    #[test]
    fn questions_name_the_folders_and_counts_in_every_language() {
        for lang in Language::ALL {
            let l = layout();
            let remove = question_text(lang, &Question::Remove(UndoSummary { can_undo: 0, cannot_undo: 3 }), &l);
            assert!(remove.contains(r"C:\Program Files\WinBlast0") && remove.contains('3'), "{lang:?}: {remove}");
            let undo = question_text(lang, &Question::UndoFirst(UndoSummary { can_undo: 12, cannot_undo: 4 }), &l);
            assert!(undo.contains("12") && undo.contains('4'), "{lang:?}: {undo}");
            let keep = question_text(lang, &Question::KeepData { open: 7 }, &l);
            assert!(keep.contains(r"C:\ProgramData\WinBlast0") && keep.contains(r"AppData\Local\WinBlast0") && keep.contains('7'));
            assert!(!question_text(lang, &Question::KeepData { open: 0 }, &l).contains('7'));
        }
    }

    #[test]
    fn the_result_says_what_waits_for_a_restart() {
        let report = UninstallReport {
            tasks_removed: 1,
            shortcut: Removal::Removed { parked: 0 },
            entry_removed: true,
            program: Removal::Removed { parked: 1 },
            data: None,
            settings: None,
            problems: vec![],
        };
        let t = result_text(Language::English, &report, Some(5), &layout());
        assert!(t.contains("was removed") && t.contains("5 changes were undone"), "{t}");
        assert!(t.contains(r"AppData\Local\Temp") && !t.contains("still in use"), "{t}");
        let late = UninstallReport { program: Removal::AtRestart, problems: vec!["shortcut: denied".into()], ..report };
        let t = result_text(Language::English, &late, None, &layout());
        assert!(t.contains("next restart") && t.contains("shortcut: denied"), "{t}");
    }
}
