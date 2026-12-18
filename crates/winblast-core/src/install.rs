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

// ---- Install and uninstall from Settings and Windows' list of apps (2.0) -------------------------
//
// These are system changes outside the tweak ledger: Install adds the program copy, a Start menu
// shortcut and the uninstall entry; Uninstall removes exactly these again. The engine drives them
// through `SystemBackend` (`crate::tools::installer` in the main crate), so the sandbox can test them.

/// First argument that starts the uninstall instead of the window (`"…\winblast0.exe" uninstall`).
pub const UNINSTALL_ARG: &str = "uninstall";

/// With [`UNINSTALL_ARG`]: no questions; removes the program, keeps the changes and the undo history.
pub const QUIET_ARG: &str = "/quiet";

/// Name in the Start menu and in Windows' list of installed apps.
pub const DISPLAY_NAME: &str = "WinBlast Optimizer";

/// Publisher in Windows' list of installed apps (the same name as in the file's version info).
pub const PUBLISHER: &str = "Konstrukturmx";

/// The uninstall entry under `HKLM` (the key name stays WinBlast0, like the folders).
pub const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinBlast0";

/// `C:\ProgramData\Microsoft\Windows\Start Menu\Programs\WinBlast Optimizer.lnk`
pub fn start_menu_shortcut() -> Option<PathBuf> {
    crate::process::known_common_programs_dir().map(|d| d.join(format!("{DISPLAY_NAME}.lnk")))
}

/// Copy `from` (the running, signature-checked program file) to `target` under Program Files.
/// The same checks as for the start-up copy: a file that is not a signed WinBlast0 release of this
/// version is refused (own debug builds excepted). Nothing to do when `from` is `target`.
pub fn install_program(from: &Path, target: &Path) -> Result<(), String> {
    if same_file(from, target) {
        return Ok(());
    }
    install_copy(from, target, UNSIGNED_ALLOWED)
}

fn same_file(a: &Path, b: &Path) -> bool {
    let clean = |p: &Path| updater::clean_exe_path(&p.to_string_lossy()).to_lowercase();
    clean(a) == clean(b)
}

/// Write a shortcut `link` that starts `target`.
#[cfg(windows)]
pub fn create_shortcut(link: &Path, target: &Path, description: &str) -> Result<(), String> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: balances the successful CoInitializeEx of this thread.
                unsafe { CoUninitialize() };
            }
        }
    }

    let folder = link.parent().ok_or("no folder")?;
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let workdir = target.parent().ok_or("no folder")?;
    // SAFETY: COM is initialized for this thread and uninitialized by the guard.
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if hr != S_OK && hr != S_FALSE && hr != RPC_E_CHANGED_MODE {
        return Err(format!("COM: {hr:?}"));
    }
    let _guard = ComGuard(hr == S_OK || hr == S_FALSE);
    let failed = |e: windows::core::Error| format!("{}: {}", link.display(), e.message());
    // SAFETY: plain COM calls on interfaces owned by this function; every string outlives its call.
    unsafe {
        let shell_link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(failed)?;
        shell_link.SetPath(&HSTRING::from(target.as_os_str())).map_err(failed)?;
        shell_link.SetWorkingDirectory(&HSTRING::from(workdir.as_os_str())).map_err(failed)?;
        shell_link.SetDescription(&HSTRING::from(description)).map_err(failed)?;
        shell_link.SetIconLocation(&HSTRING::from(target.as_os_str()), 0).map_err(failed)?;
        let file: IPersistFile = shell_link.cast().map_err(failed)?;
        file.Save(&HSTRING::from(link.as_os_str()), true).map_err(failed)?;
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn create_shortcut(_link: &Path, _target: &Path, _description: &str) -> Result<(), String> {
    Err("not supported".to_string())
}

/// Let Windows delete `path` (a file, or an empty folder) at the next restart. Needs administrator
/// rights. Windows keeps the order: files first, then their folders.
#[cfg(windows)]
pub fn delete_at_restart(path: &Path) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
    // SAFETY: the path string outlives the call; a null target means "delete".
    unsafe { MoveFileExW(&HSTRING::from(path.as_os_str()), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT) }
        .map_err(|e| format!("{}: {}", path.display(), e.message()))
}

#[cfg(not(windows))]
pub fn delete_at_restart(_path: &Path) -> Result<(), String> {
    Err("not supported".to_string())
}

/// What became of a file or folder that was to be removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    /// It was not there.
    Absent,
    /// It is gone. `parked` files that Windows would not delete yet (the running program, a file
    /// held open) were moved out of the way first and are deleted at the next restart.
    Removed { parked: usize },
    /// Some of it is still in use; Windows deletes the rest at the next restart.
    AtRestart,
}

/// Remove `path` (a file or a folder with everything in it). Links are removed, never followed.
/// A file that cannot be deleted now is moved into `park` (same drive) and deleted from there at
/// the next restart; if it cannot be moved either, it is deleted where it is at the next restart,
/// and so is its folder.
pub fn remove_path(path: &Path, park: &Path) -> Result<Removal, String> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Removal::Absent),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut left = Leftovers::default();
    if meta.is_dir() && !trust::is_link(path) && !meta.file_type().is_symlink() {
        if std::fs::remove_dir_all(path).is_ok() {
            return Ok(Removal::Removed { parked: 0 });
        }
        remove_tree_slowly(path, park, &mut left)?;
    } else {
        remove_one(path, meta.is_dir(), park, &mut left)?;
    }
    Ok(if left.in_place { Removal::AtRestart } else { Removal::Removed { parked: left.parked } })
}

#[derive(Default)]
struct Leftovers {
    parked: usize,
    in_place: bool,
}

fn remove_tree_slowly(dir: &Path, park: &Path, left: &mut Leftovers) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
        if meta.is_dir() && !meta.file_type().is_symlink() && !trust::is_link(&p) {
            remove_tree_slowly(&p, park, left)?;
        } else {
            remove_one(&p, meta.is_dir(), park, left)?;
        }
    }
    if std::fs::remove_dir(dir).is_err() {
        delete_at_restart(dir)?;
        left.in_place = true;
    }
    Ok(())
}

/// One file, or a link (to a folder: `is_dir`), removed without following it.
fn remove_one(p: &Path, is_dir: bool, park: &Path, left: &mut Leftovers) -> Result<(), String> {
    let removed = if is_dir { std::fs::remove_dir(p) } else { std::fs::remove_file(p) };
    if removed.is_ok() {
        return Ok(());
    }
    // A running program cannot be deleted, but it can be renamed (it stays mapped).
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let stamp = chrono::Local::now().format("%Y%m%d%H%M%S%3f");
    let aside = park.join(format!("WinBlast0-removed-{stamp}-{}-{name}", left.parked));
    if !is_dir && std::fs::create_dir_all(park).is_ok() && std::fs::rename(p, &aside).is_ok() {
        delete_at_restart(&aside)?;
        left.parked += 1;
        return Ok(());
    }
    delete_at_restart(p)?;
    left.in_place = true;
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
    fn remove_path_removes_files_and_folders_and_reports_absence() {
        let root = std::env::temp_dir().join(format!("wb0-remove-{}", std::process::id()));
        let park = root.join("park");
        let dir = root.join("WinBlast0");
        std::fs::create_dir_all(dir.join("logs")).unwrap();
        std::fs::write(dir.join("winblast0.exe"), b"MZ").unwrap();
        std::fs::write(dir.join("logs").join("winblast0.log"), b"line").unwrap();
        assert_eq!(remove_path(&dir, &park).unwrap(), Removal::Removed { parked: 0 });
        assert!(!dir.exists());
        assert_eq!(remove_path(&dir, &park).unwrap(), Removal::Absent, "a second run finds nothing");
        let file = root.join("one.lnk");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(remove_path(&file, &park).unwrap(), Removal::Removed { parked: 0 });
        assert!(!file.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn installing_the_running_installed_copy_copies_nothing() {
        let p = Path::new(r"C:\Program Files\WinBlast0\winblast0.exe");
        assert!(same_file(p, Path::new(r"c:\program files\winblast0\WINBLAST0.EXE")));
        assert!(!same_file(p, Path::new(r"C:\Users\me\Downloads\winblast0.exe")));
        // Nothing is read or written for the same file, so this works without Program Files access.
        assert!(install_program(p, p).is_ok());
    }

    #[test]
    fn the_copy_lives_under_program_files() {
        let exe = installed_exe().expect("Program Files");
        assert!(exe.ends_with(r"WinBlast0\winblast0.exe"), "{}", exe.display());
        assert!(exe.starts_with(crate::process::known_program_files_dir().unwrap()));
    }
}
