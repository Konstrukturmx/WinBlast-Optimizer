//! The copy of WinBlast0 under Program Files that starts at sign-in.
//!
//! The start-up task runs elevated without asking. A portable WinBlast0 usually lies in a folder
//! every program of the user can write to, where any of them could put another file in its place
//! and get administrator rights at the next sign-in. So the task only ever starts a file that
//! administrators alone can change.

use std::path::{Path, PathBuf};

use super::autostart::{file_version, parse_version};
use super::{signature, trust, updater};

/// `C:\Program Files\WinBlast0\winblast0.exe`
pub fn installed_exe() -> Option<PathBuf> {
    crate::process::known_program_files_dir().map(|d| d.join("WinBlast0").join("winblast0.exe"))
}

/// Own builds carry no release signature; whoever builds one for start-up says so when compiling.
const UNSIGNED_ALLOWED: bool = cfg!(debug_assertions) || option_env!("WINBLAST_ALLOW_UNSIGNED_STARTUP").is_some();

/// Is this file really the WinBlast0 that should start elevated? Checked on the copy that nobody
/// else can change any more: the portable file could have been replaced since it was started.
fn check(copy: &Path, unsigned_allowed: bool) -> Result<(), String> {
    let sig = signature::read(copy);
    if sig.is_by(updater::RELEASE_SIGNER_THUMBPRINT) {
        let ours = parse_version(env!("CARGO_PKG_VERSION"));
        if file_version(&copy.to_string_lossy()) == Some(ours) {
            return Ok(());
        }
        return Err("the program file was replaced by another version while WinBlast0 was running".to_string());
    }
    if unsigned_allowed {
        return Ok(());
    }
    Err(format!("the program file is not a signed WinBlast0 release ({})", sig.describe()))
}

/// The program file the start-up task may run: this one if only administrators can change it,
/// otherwise the copy under Program Files, made or updated here. Needs administrator rights.
pub fn protected_exe() -> Result<PathBuf, String> {
    let running = std::env::current_exe().map_err(|e| e.to_string())?;
    let running = PathBuf::from(updater::clean_exe_path(&running.to_string_lossy()));
    if trust::is_protected_program(&running) {
        return Ok(running);
    }
    if !crate::elevation::is_elevated() {
        return Err("administrator rights are needed".to_string());
    }
    let target = installed_exe().ok_or("the Program Files folder could not be located")?;
    let ours = parse_version(env!("CARGO_PKG_VERSION"));
    if trust::is_protected_program(&target)
        && file_version(&target.to_string_lossy()).is_some_and(|v| v > ours)
        && signature::read(&target).is_by(updater::RELEASE_SIGNER_THUMBPRINT)
    {
        return Ok(target); // a newer one is there already
    }
    install_copy(&running, &target, UNSIGNED_ALLOWED)?;
    Ok(target)
}

fn install_copy(from: &Path, target: &Path, unsigned_allowed: bool) -> Result<(), String> {
    let failed = |what: &str, e: std::io::Error| format!("{what}: {e}");
    let dir = target.parent().ok_or("no folder")?;
    // A folder others could have prepared may hold files the program would load: never used.
    if std::fs::symlink_metadata(dir).is_ok() && (trust::is_link(dir) || !trust::only_admins_can_change(dir)) {
        let aside = dir.with_file_name(format!("WinBlast0-{}.untrusted", chrono::Local::now().format("%Y%m%d%H%M%S")));
        std::fs::rename(dir, &aside).map_err(|e| failed(&dir.display().to_string(), e))?;
        tracing::warn!("{} could be changed by other programs; now {}", dir.display(), aside.display());
    }
    if !dir.is_dir() {
        trust::create_protected_dir(dir)?;
    }
    let fresh = target.with_extension("new");
    let old = target.with_extension("exe.old");
    if let Err(e) = std::fs::remove_file(&fresh) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(failed(&fresh.display().to_string(), e));
        }
    }
    std::fs::copy(from, &fresh).map_err(|e| failed(&fresh.display().to_string(), e))?;
    let swapped = (|| {
        if !trust::only_admins_can_change(&fresh) {
            trust::adopt(&fresh)?;
        }
        check(&fresh, unsigned_allowed)?;
        if target.exists() {
            // It may be running (then it can be renamed, not overwritten).
            let _ = std::fs::remove_file(&old);
            std::fs::rename(target, &old).map_err(|e| failed(&target.display().to_string(), e))?;
        }
        std::fs::rename(&fresh, target).map_err(|e| {
            let _ = std::fs::rename(&old, target);
            failed(&target.display().to_string(), e)
        })
    })();
    if swapped.is_err() {
        let _ = std::fs::remove_file(&fresh);
        return swapped;
    }
    if !trust::is_protected_program(target) {
        return Err(format!("{} can be changed by other programs", target.display()));
    }
    // Not while an old copy still runs; then the next time.
    let _ = std::fs::remove_file(&old);
    tracing::info!("installed {}", target.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsigned_files_are_refused_unless_the_build_allows_them() {
        let p = std::env::temp_dir().join(format!("wb0-install-{}.exe", std::process::id()));
        std::fs::write(&p, b"MZ not a real program").unwrap();
        assert!(check(&p, false).unwrap_err().contains("not a signed"));
        assert!(check(&p, true).is_ok());
        std::fs::remove_file(&p).unwrap();
        // Signed by somebody else.
        let other = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("assets/pawnio/PawnIO_setup.exe");
        assert!(check(&other, false).is_err());
    }

    #[test]
    fn the_copy_lives_under_program_files() {
        let exe = installed_exe().expect("Program Files");
        assert!(exe.ends_with(r"WinBlast0\winblast0.exe"), "{}", exe.display());
        assert!(exe.starts_with(crate::process::known_program_files_dir().unwrap()));
    }
}
