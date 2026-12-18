//! Where WinBlast0 keeps its undo ledger, profile and logs (moved out of `backend.rs` in 2.0 M1 so
//! the lowest layer can find the folder too).

use std::path::PathBuf;

/// Undo histories that are not used, for the window to say so.
static UNUSED_HISTORY: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Older undo histories that were found but are not used because other programs could have changed
/// them. Empties the list.
pub fn take_unused_history() -> Vec<PathBuf> {
    std::mem::take(&mut *UNUSED_HISTORY.lock().unwrap_or_else(|p| p.into_inner()))
}

pub const LEDGER_FILE: &str = "winblast0_ledger.db";

/// Undo history of per-user changes the window made itself (2.0 two processes, when the elevated
/// agent runs under another account than the signed-in user).
pub const USER_LEDGER_FILE: &str = "winblast0_user_ledger.db";

/// `%LOCALAPPDATA%\WinBlast0\winblast0_user_ledger.db`: the per-user undo history. Only the
/// window without administrator rights writes and reads it, and only for tweaks that write the
/// user's own settings (`HKCU`), so a file the user can change can only ever restore the user's
/// own settings. The elevated agent never reads it.
pub fn user_ledger_path() -> Option<PathBuf> {
    crate::process::known_local_app_data_dir().map(|p| p.join("WinBlast0").join(USER_LEDGER_FILE))
}

fn note_unused_history(path: PathBuf) {
    tracing::warn!("undo history not used, other programs could have changed it: {}", path.display());
    let mut list = UNUSED_HISTORY.lock().unwrap_or_else(|p| p.into_inner());
    if !list.contains(&path) {
        list.push(path);
    }
}

/// Where the undo ledger and the profile live: `%ProgramData%\WinBlast0`.
///
/// Undo writes what the ledger says, so an elevated WinBlast0 only uses a folder nobody else could
/// have written to. One that others could have prepared is set aside and made anew; if that fails
/// too, a folder under Program Files is used, and never one that other programs can write to.
pub fn data_dir() -> PathBuf {
    use crate::process::{known_local_app_data_dir, known_program_data_dir, known_program_files_dir};
    // Known folders, not environment variables: those belong to whoever started the process.
    let shared = known_program_data_dir().map(|p| p.join("WinBlast0"));
    let own = known_local_app_data_dir().map(|p| p.join("WinBlast0"));
    if crate::elevation::is_elevated() {
        if let Some(dir) = &shared {
            let first_time = !dir.join(LEDGER_FILE).is_file();
            if use_protected(dir) {
                // Up to 1.9.1 the history was kept here when the shared folder was not usable.
                if let Some(old) = own.map(|o| o.join(LEDGER_FILE)).filter(|o| first_time && o.is_file()) {
                    note_unused_history(old);
                }
                return dir.clone();
            }
            let stamp = chrono::Local::now().format("%Y%m%d%H%M%S");
            let aside = dir.with_file_name(format!("WinBlast0-{stamp}.untrusted"));
            if std::fs::rename(dir, &aside).is_ok() && use_protected(dir) {
                if aside.join(LEDGER_FILE).is_file() {
                    note_unused_history(aside.join(LEDGER_FILE));
                }
                return dir.clone();
            }
        }
        if let Some(program) = known_program_files_dir().map(|p| p.join("WinBlast0")) {
            let data = program.join("data");
            if use_protected(&program) && use_protected(&data) {
                return data;
            }
        }
        // No such folder can exist: opening the ledger fails and the window says so.
        return PathBuf::from(r"\\?\WinBlast0-no-protected-folder");
    }
    // Inspection mode only reads a ledger that is there.
    [shared, own]
        .into_iter()
        .flatten()
        .find(|dir| dir.join(LEDGER_FILE).is_file() || can_write_to(dir))
        .unwrap_or_else(|| std::env::temp_dir().join("WinBlast0"))
}

/// Create `dir` if needed and try to put a file there.
fn can_write_to(dir: &std::path::Path) -> bool {
    let probe = dir.join(".write_probe");
    let ok = std::fs::create_dir_all(dir).is_ok() && std::fs::write(&probe, []).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Make sure only administrators can write to `dir` (created if needed).
fn use_protected(dir: &std::path::Path) -> bool {
    match crate::trust::secure_data_dir(dir) {
        Ok(aside) => {
            for file in aside.into_iter().filter(|f| f.to_string_lossy().contains(&format!("{LEDGER_FILE}-2"))) {
                note_unused_history(file);
            }
            true
        }
        Err(e) => {
            tracing::error!("data folder not used: {e}");
            false
        }
    }
}
