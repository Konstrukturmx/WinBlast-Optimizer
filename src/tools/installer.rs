//! Install WinBlast Optimizer on this PC, and remove it again (2.0, M2 "Installer").
//!
//! The portable program file keeps working as before. Install copies the running, signature-checked
//! file to `%ProgramFiles%\WinBlast0\winblast0.exe`, adds a Start menu shortcut and writes the
//! uninstall entry Windows' list of installed apps reads. Uninstall (`winblast0.exe uninstall`, or
//! the Settings page) removes exactly these again, plus the start-up tasks that start that copy;
//! the data folder (undo history) and the settings stay unless the user chooses to delete them.
//!
//! These changes are not in the tweak ledger: Install and Uninstall reverse each other, and both
//! can run any number of times. Every file and registry write goes through [`SystemBackend`], so
//! the sandbox tests all of it; the real thing is tested in the VM (`tests/vm_installer.rs`).

use std::path::{Path, PathBuf};

use crate::backend::SystemBackend;
use crate::backup::state_ledger::StateLedger;
use crate::core::error::{Result, WinBlastError};
pub use crate::core::install::{Removal, DISPLAY_NAME, PUBLISHER, QUIET_ARG, UNINSTALL_ARG, UNINSTALL_KEY};

/// Hive of [`UNINSTALL_KEY`].
pub const HIVE: &str = "HKLM";

/// Where Windows keeps the files it deletes at the next restart.
const PENDING_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager";
const PENDING_VALUE: &str = "PendingFileRenameOperations";

/// Where the installed copy and everything that belongs to it live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallLayout {
    /// `%ProgramFiles%\WinBlast0\winblast0.exe`
    pub exe: PathBuf,
    /// Start menu shortcut for all users.
    pub shortcut: PathBuf,
    /// Undo history, logs, profile (`%ProgramData%\WinBlast0`).
    pub data_dir: PathBuf,
    /// Settings of the account (`%LOCALAPPDATA%\WinBlast0`).
    pub settings_dir: Option<PathBuf>,
    /// Folder (on the system drive) where files in use are moved before they are deleted at the
    /// next restart.
    pub park: PathBuf,
}

impl InstallLayout {
    /// `%ProgramFiles%\WinBlast0`
    pub fn dir(&self) -> &Path {
        self.exe.parent().unwrap_or(&self.exe)
    }
}

/// One value of the uninstall entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryValue {
    Text(String),
    Number(u32),
}

/// The values of the uninstall entry for `exe` of `version`, `size_bytes` measured from the file.
pub fn entry_values(exe: &Path, version: &str, size_bytes: u64) -> Vec<(&'static str, EntryValue)> {
    let exe_s = exe.display().to_string();
    let dir = exe.parent().map(|d| d.display().to_string()).unwrap_or_default();
    let text = EntryValue::Text;
    // Windows shows EstimatedSize in KB.
    let kb = u32::try_from(size_bytes.div_ceil(1024)).unwrap_or(u32::MAX);
    vec![
        ("DisplayName", text(DISPLAY_NAME.to_string())),
        ("DisplayVersion", text(version.to_string())),
        ("Publisher", text(PUBLISHER.to_string())),
        ("InstallLocation", text(dir)),
        ("DisplayIcon", text(format!("{exe_s},0"))),
        ("UninstallString", text(format!("\"{exe_s}\" {UNINSTALL_ARG}"))),
        ("QuietUninstallString", text(format!("\"{exe_s}\" {UNINSTALL_ARG} {QUIET_ARG}"))),
        ("NoModify", EntryValue::Number(1)),
        ("NoRepair", EntryValue::Number(1)),
        ("EstimatedSize", EntryValue::Number(kb)),
    ]
}

/// What is on this PC now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallState {
    /// No uninstall entry: WinBlast runs as a portable file only.
    NotInstalled,
    /// The uninstall entry exists. `running_installed`: this process is the installed copy.
    Installed { running_installed: bool, version: Option<String> },
}

pub fn state(backend: &dyn SystemBackend, layout: &InstallLayout, running: &Path) -> InstallState {
    if !backend.reg_key_exists(HIVE, UNINSTALL_KEY) {
        return InstallState::NotInstalled;
    }
    InstallState::Installed {
        running_installed: same_path(running, &layout.exe),
        version: backend.reg_get_string(HIVE, UNINSTALL_KEY, "DisplayVersion", None).map(|v| v.value),
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    let clean = |p: &Path| crate::core::updater::clean_exe_path(&p.to_string_lossy()).to_lowercase();
    clean(a) == clean(b)
}

/// What an install did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallReport {
    /// The installed program file.
    pub exe: PathBuf,
    /// Its size, read from the file after copying.
    pub size_bytes: u64,
}

/// Install the running program file `running` as `version`. Running it again repairs a missing
/// part and changes nothing else. When a step fails, what this call added is removed again.
pub fn install(
    backend: &dyn SystemBackend,
    layout: &InstallLayout,
    running: &Path,
    version: &str,
) -> Result<InstallReport> {
    if !backend.is_elevated() {
        return Err(WinBlastError::ElevationRequired("installing writes to Program Files".into()));
    }
    if pending_delete_at_restart(backend, layout.dir()) {
        return Err(WinBlastError::Install(format!(
            "an earlier uninstall deletes {} at the next restart; restart Windows, then install again",
            layout.dir().display()
        )));
    }
    let had_exe = backend.file_size(&layout.exe).is_some();
    let had_shortcut = backend.file_size(&layout.shortcut).is_some();
    let had_entry = backend.reg_key_exists(HIVE, UNINSTALL_KEY);
    // Signature check and copy (nothing is copied when this already is the installed copy).
    backend.install_program_file(running, &layout.exe)?;
    let written = (|| -> Result<u64> {
        let size = backend
            .file_size(&layout.exe)
            .ok_or_else(|| WinBlastError::Install(format!("{} is missing after copying", layout.exe.display())))?;
        backend.create_shortcut(&layout.shortcut, &layout.exe, DISPLAY_NAME)?;
        write_entry(backend, &layout.exe, version, size)?;
        Ok(size)
    })();
    match written {
        Ok(size_bytes) => {
            tracing::info!("installed {} ({size_bytes} bytes)", layout.exe.display());
            Ok(InstallReport { exe: layout.exe.clone(), size_bytes })
        }
        Err(e) => {
            // Take back what this call added; what was there before stays.
            if !had_entry {
                let _ = backend.reg_delete_tree(HIVE, UNINSTALL_KEY);
            }
            if !had_shortcut {
                let _ = backend.remove_path(&layout.shortcut);
            }
            if !had_exe && !same_path(running, &layout.exe) {
                let _ = backend.remove_path(layout.dir());
            }
            Err(e)
        }
    }
}

fn write_entry(backend: &dyn SystemBackend, exe: &Path, version: &str, size: u64) -> Result<()> {
    for (name, value) in entry_values(exe, version, size) {
        match value {
            EntryValue::Text(s) => backend.reg_set_string_literal(HIVE, UNINSTALL_KEY, name, &s, false)?,
            EntryValue::Number(n) => backend.reg_set_dword_literal(HIVE, UNINSTALL_KEY, name, n)?,
        }
    }
    Ok(())
}

/// At launch of the installed copy: after an update the entry still names the old version and
/// size; write the new ones. Returns whether anything changed.
pub fn refresh_entry(backend: &dyn SystemBackend, layout: &InstallLayout, running: &Path, version: &str) -> Result<bool> {
    let InstallState::Installed { running_installed: true, version: listed } = state(backend, layout, running) else {
        return Ok(false);
    };
    let Some(size) = backend.file_size(&layout.exe) else { return Ok(false) };
    let kb = u32::try_from(size.div_ceil(1024)).unwrap_or(u32::MAX);
    if listed.as_deref() == Some(version) && backend.reg_get_dword(HIVE, UNINSTALL_KEY, "EstimatedSize") == Some(kb) {
        return Ok(false);
    }
    write_entry(backend, &layout.exe, version, size)?;
    Ok(true)
}

/// True when Windows is set to delete something in `dir` at the next restart (an earlier uninstall
/// that could not remove everything). Installing before that restart would be undone by it.
pub fn pending_delete_at_restart(backend: &dyn SystemBackend, dir: &Path) -> bool {
    let Some(raw) = backend.reg_get_raw(HIVE, PENDING_KEY, PENDING_VALUE) else { return false };
    let dir = dir.to_string_lossy().trim_end_matches('\\').to_lowercase();
    pending_deletes(&raw.hex_bytes).iter().any(|p| {
        let p = p.to_lowercase();
        p == dir || p.starts_with(&format!("{dir}\\"))
    })
}

/// Paths of `PendingFileRenameOperations` (REG_MULTI_SZ, pairs of source and target) that are
/// deleted, not renamed, without the `\??\` prefix.
pub fn pending_deletes(hex_bytes: &str) -> Vec<String> {
    let bytes: Vec<u8> = (0..hex_bytes.len() / 2)
        .filter_map(|i| u8::from_str_radix(hex_bytes.get(2 * i..2 * i + 2)?, 16).ok())
        .collect();
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    // Empty strings matter here (an empty target means "delete"), so split on every NUL and
    // drop only the list's closing terminator.
    let mut strings: Vec<String> = units.split(|u| *u == 0).map(String::from_utf16_lossy).collect();
    while strings.len() % 2 == 1 || (strings.len() >= 2 && strings[strings.len() - 2..].iter().all(String::is_empty)) {
        if strings.pop().is_none() {
            break;
        }
    }
    strings
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|[_, target]| target.is_empty())
        .map(|[source, _]| source.trim_start_matches(r"\??\").to_string())
        .collect()
}

/// Changes in the undo history that are still on this PC.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UndoSummary {
    /// WinBlast can undo these.
    pub can_undo: usize,
    /// These cannot be undone by WinBlast (removed apps, deleted files and the like).
    pub cannot_undo: usize,
}

pub fn undo_summary(ledger: &StateLedger) -> Result<UndoSummary> {
    let mut s = UndoSummary::default();
    for e in ledger.get_history()?.iter().filter(|e| !e.rolled_back) {
        if e.is_reversible() {
            s.can_undo += 1;
        } else {
            s.cannot_undo += 1;
        }
    }
    Ok(s)
}

/// "Undo everything first": the same undo the History page runs, for every change it can still
/// undo. Returns how many were undone.
pub fn undo_everything(ledger: &StateLedger, backend: &dyn SystemBackend) -> Result<usize> {
    crate::executor::engine::undo_all_with(ledger, backend)
}

/// What the user chose for the uninstall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UninstallOptions {
    /// Keep the undo history, logs and settings (the default).
    pub keep_data: bool,
}

impl Default for UninstallOptions {
    fn default() -> Self {
        Self { keep_data: true }
    }
}

/// What an uninstall did. `problems` lists the steps that failed; the others ran anyway.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UninstallReport {
    pub tasks_removed: usize,
    pub shortcut: Removal,
    pub entry_removed: bool,
    pub program: Removal,
    /// `None` when the data was kept.
    pub data: Option<Removal>,
    pub settings: Option<Removal>,
    pub problems: Vec<String>,
}

impl UninstallReport {
    /// Something is only deleted at the next restart.
    pub fn needs_restart(&self) -> bool {
        [Some(self.program), self.data, self.settings].iter().flatten().any(|r| *r == Removal::AtRestart)
    }

    /// Files moved aside and deleted at the next restart.
    pub fn parked(&self) -> usize {
        [Some(self.program), self.data, self.settings]
            .iter()
            .flatten()
            .map(|r| if let Removal::Removed { parked } = r { *parked } else { 0 })
            .sum()
    }
}

/// Remove the start-up tasks, the shortcut, the uninstall entry and the program folder, and the
/// data and settings folders unless they are kept. Each step runs even when an earlier one failed.
/// Running it again finds nothing and changes nothing.
pub fn uninstall(backend: &dyn SystemBackend, layout: &InstallLayout, options: UninstallOptions) -> Result<UninstallReport> {
    if !backend.is_elevated() {
        return Err(WinBlastError::ElevationRequired("uninstalling changes Program Files".into()));
    }
    let mut problems = Vec::new();
    let mut note = |what: &str, e: WinBlastError| {
        tracing::warn!("uninstall: {what}: {e}");
        problems.push(format!("{what}: {e}"));
    };
    let tasks_removed = backend.remove_startup_tasks().unwrap_or_else(|e| {
        note("start-up task", e);
        0
    });
    let shortcut = backend.remove_path(&layout.shortcut).unwrap_or_else(|e| {
        note("shortcut", e);
        Removal::AtRestart
    });
    let entry_removed = backend.reg_key_exists(HIVE, UNINSTALL_KEY);
    if entry_removed {
        if let Err(e) = backend.reg_delete_tree(HIVE, UNINSTALL_KEY) {
            note("uninstall entry", e);
        }
    }
    // The data folder may lie inside the program folder (when ProgramData could not be used).
    let data_inside = layout.data_dir.starts_with(layout.dir());
    let program = if options.keep_data && data_inside {
        remove_program_files_only(backend, layout)
    } else {
        backend.remove_path(layout.dir())
    }
    .unwrap_or_else(|e| {
        note("program folder", e);
        Removal::AtRestart
    });
    let (mut data, mut settings) = (None, None);
    if !options.keep_data {
        let mut remove_own = |dir: &Path, what: &str| {
            if !is_own_folder(dir) {
                note(what, WinBlastError::Install(format!("{} is not a WinBlast0 folder; left as it is", dir.display())));
                return None;
            }
            Some(backend.remove_path(dir).unwrap_or_else(|e| {
                note(what, e);
                Removal::AtRestart
            }))
        };
        data = if data_inside && program != Removal::AtRestart {
            Some(Removal::Removed { parked: 0 })
        } else {
            remove_own(&layout.data_dir, "data folder")
        };
        settings = layout.settings_dir.as_deref().and_then(|d| remove_own(d, "settings folder"));
    }
    Ok(UninstallReport { tasks_removed, shortcut, entry_removed, program, data, settings, problems })
}

/// A question the uninstall asks before it changes anything (the window shows it as a dialog).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// Remove WinBlast Optimizer from this PC? Yes / No. With what the undo history holds.
    Remove(UndoSummary),
    /// Undo the changes first? Yes / No / Cancel.
    UndoFirst(UndoSummary),
    /// Undo did not undo everything (`done` were undone); remove anyway? Yes / No.
    RemoveAfterFailedUndo { done: usize, error: String },
    /// Keep the undo history and settings? Yes = keep (default) / No = delete. `open` changes
    /// could no longer be undone without them.
    KeepData { open: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    Cancel,
}

/// How the uninstall ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UninstallOutcome {
    /// The user said no; nothing was removed (changes already undone stay undone).
    Cancelled,
    /// `undone`: changes undone first (`None` = not asked or declined).
    Done { report: UninstallReport, undone: Option<usize> },
}

/// The whole uninstall: ask, undo first if wanted, ask about the data, remove. `ledger_path` is the
/// undo history (it is opened only when it exists and closed before its folder is removed).
/// `quiet`: no questions; the changes and the data stay.
pub fn run_uninstall(
    backend: &dyn SystemBackend,
    layout: &InstallLayout,
    ledger_path: &Path,
    quiet: bool,
    ask: &mut dyn FnMut(&Question) -> Answer,
) -> Result<UninstallOutcome> {
    if !backend.is_elevated() {
        return Err(WinBlastError::ElevationRequired("uninstalling changes Program Files".into()));
    }
    if quiet {
        let report = uninstall(backend, layout, UninstallOptions::default())?;
        return Ok(UninstallOutcome::Done { report, undone: None });
    }
    // Opened only when it exists: the uninstall never creates an empty history.
    let ledger = if backend.file_size(ledger_path).is_some() { Some(StateLedger::new(ledger_path)?) } else { None };
    let before = ledger.as_ref().map(undo_summary).transpose()?.unwrap_or_default();
    if ask(&Question::Remove(before)) != Answer::Yes {
        return Ok(UninstallOutcome::Cancelled);
    }
    let mut undone = None;
    let mut open = before.can_undo;
    if let Some(ledger) = ledger {
        if before.can_undo > 0 {
            match ask(&Question::UndoFirst(before)) {
                Answer::Cancel => return Ok(UninstallOutcome::Cancelled),
                Answer::No => {}
                Answer::Yes => {
                    let result = undo_everything(&ledger, backend);
                    let after = undo_summary(&ledger)?;
                    let done = before.can_undo - after.can_undo.min(before.can_undo);
                    open = after.can_undo;
                    undone = Some(done);
                    if let Err(e) = result {
                        let q = Question::RemoveAfterFailedUndo { done, error: e.to_string() };
                        if ask(&q) != Answer::Yes {
                            return Ok(UninstallOutcome::Cancelled);
                        }
                    }
                }
            }
        }
        // Closed here, before its folder may be removed.
        drop(ledger);
    }
    let keep_data = match ask(&Question::KeepData { open }) {
        Answer::No => false,
        Answer::Yes => true,
        Answer::Cancel => return Ok(UninstallOutcome::Cancelled),
    };
    let report = uninstall(backend, layout, UninstallOptions { keep_data })?;
    Ok(UninstallOutcome::Done { report, undone })
}

/// Only the program files (current, `.exe.old` and `.new` from updates), not the folder.
fn remove_program_files_only(backend: &dyn SystemBackend, layout: &InstallLayout) -> Result<Removal> {
    let mut result = Removal::Absent;
    for file in [layout.exe.clone(), layout.exe.with_extension("exe.old"), layout.exe.with_extension("new")] {
        match backend.remove_path(&file)? {
            Removal::Absent => {}
            Removal::AtRestart => result = Removal::AtRestart,
            Removal::Removed { parked } => {
                if let Removal::Removed { parked: p } = &mut result {
                    *p += parked;
                } else if result == Removal::Absent {
                    result = Removal::Removed { parked };
                }
            }
        }
    }
    Ok(result)
}

/// Only folders WinBlast made are deleted: `…\WinBlast0`, or `…\WinBlast0\data`.
fn is_own_folder(dir: &Path) -> bool {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase());
    match name(dir).as_deref() {
        Some("winblast0") => true,
        Some("data") => dir.parent().and_then(name).as_deref() == Some("winblast0"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn multi_sz(strings: &[&str]) -> String {
        let mut units: Vec<u16> = Vec::new();
        for s in strings {
            units.extend(s.encode_utf16());
            units.push(0);
        }
        units.push(0);
        units.iter().flat_map(|u| u.to_le_bytes()).map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn pending_deletes_are_the_pairs_without_a_target() {
        let hex = multi_sz(&[
            r"\??\C:\Program Files\WinBlast0\winblast0.exe",
            "",
            r"\??\C:\old.txt",
            r"\??\C:\new.txt",
            r"\??\C:\Program Files\WinBlast0",
            "",
        ]);
        assert_eq!(
            pending_deletes(&hex),
            vec![r"C:\Program Files\WinBlast0\winblast0.exe".to_string(), r"C:\Program Files\WinBlast0".to_string()]
        );
        assert!(pending_deletes("").is_empty());
    }

    #[test]
    fn only_winblast_folders_are_deleted() {
        assert!(is_own_folder(Path::new(r"C:\ProgramData\WinBlast0")));
        assert!(is_own_folder(Path::new(r"C:\Program Files\WinBlast0\data")));
        assert!(!is_own_folder(Path::new(r"C:\ProgramData")));
        assert!(!is_own_folder(Path::new(r"C:\Windows\data")));
        assert!(!is_own_folder(Path::new(r"C:\")));
    }

    #[test]
    fn entry_values_name_the_installed_file() {
        let v = entry_values(Path::new(r"C:\Program Files\WinBlast0\winblast0.exe"), "2.0.0", 10_000_001);
        let get = |n: &str| v.iter().find(|(k, _)| *k == n).map(|(_, v)| v.clone()).unwrap();
        assert_eq!(get("UninstallString"), EntryValue::Text(r#""C:\Program Files\WinBlast0\winblast0.exe" uninstall"#.into()));
        assert_eq!(
            get("QuietUninstallString"),
            EntryValue::Text(r#""C:\Program Files\WinBlast0\winblast0.exe" uninstall /quiet"#.into())
        );
        assert_eq!(get("InstallLocation"), EntryValue::Text(r"C:\Program Files\WinBlast0".into()));
        assert_eq!(get("EstimatedSize"), EntryValue::Number(9766), "KB, rounded up");
    }
}
