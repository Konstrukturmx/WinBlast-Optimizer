//! Install and uninstall of WinBlast itself against real Windows: Program Files, the Start menu
//! shortcut, the uninstall entry under HKLM, the start-up task and delete-at-restart. Guarded three
//! times: the "vm-tests" feature, WINBLAST_VM_AGGRESSIVE=1 and a VM BIOS. Run only in a disposable
//! VM that is put back to a checkpoint afterwards, elevated, one test at a time:
//!   WINBLAST_VM_AGGRESSIVE=1 cargo test --features vm-tests --test vm_installer -- --include-ignored --test-threads=1 --nocapture
//! With `winblast0.exe` (a signed release, or a debug build) next to the test program, that file is
//! installed; otherwise the test program itself (debug builds accept unsigned files).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use winblast0::backend::{RealBackend, SystemBackend};
use winblast0::core::install::Removal;
use winblast0::tools::installer::{self, InstallState, UninstallOptions, HIVE, UNINSTALL_KEY};
use winreg::enums::*;
use winreg::RegKey;

fn guard() -> bool {
    if std::env::var("WINBLAST_VM_AGGRESSIVE").ok().as_deref() != Some("1") {
        eprintln!("skipped: WINBLAST_VM_AGGRESSIVE != 1");
        return false;
    }
    let bios = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\BIOS")
        .and_then(|k| k.get_value::<String, _>("SystemProductName"))
        .unwrap_or_default();
    assert!(
        bios.contains("Virtual Machine") || bios.contains("VMware") || bios.contains("VirtualBox"),
        "refusing to run installer tests on a non-VM host (SystemProductName = {bios:?})"
    );
    assert!(RealBackend.is_elevated(), "installer VM tests need an elevated token");
    true
}

fn program_to_install() -> PathBuf {
    let here = std::env::current_exe().unwrap();
    let next_to = here.with_file_name("winblast0.exe");
    if next_to.is_file() {
        next_to
    } else {
        here
    }
}

/// A value of the uninstall entry as `reg.exe` reads it (not WinBlast's own reader).
fn reg_query(name: &str) -> Option<String> {
    let key = format!(r"HKLM\{UNINSTALL_KEY}");
    let out = Command::new("reg").args(["query", &key, "/v", name]).output().unwrap();
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let line = text.lines().find(|l| l.trim_start().starts_with(name))?.to_string();
    let mut parts = line.split_whitespace();
    parts.next(); // name
    parts.next(); // type
    Some(parts.collect::<Vec<_>>().join(" "))
}

fn entry_exists() -> bool {
    let key = format!(r"HKLM\{UNINSTALL_KEY}");
    Command::new("reg").args(["query", &key]).output().unwrap().status.success()
}

fn pending_restart_paths() -> Vec<String> {
    RealBackend
        .reg_get_raw(HIVE, r"SYSTEM\CurrentControlSet\Control\Session Manager", "PendingFileRenameOperations")
        .map(|raw| installer::pending_deletes(&raw.hex_bytes))
        .unwrap_or_default()
}

/// Install, install again, turn on the start-up task, uninstall (data kept), uninstall again.
/// Checks every value of the uninstall entry with reg.exe, that the copy is a whole, protected
/// file, that the shortcut is a real .lnk, and that uninstall removes the entry, the shortcut, the
/// folder and the task and leaves the undo history.
#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "changes Program Files and HKLM; VM only")]
fn vm_install_then_uninstall_round_trip() {
    if !guard() {
        return;
    }
    let backend = RealBackend;
    let layout = backend.install_layout().expect("layout");
    let _ = installer::uninstall(&backend, &layout, UninstallOptions::default());
    let from = program_to_install();
    let version = env!("CARGO_PKG_VERSION");

    let report = installer::install(&backend, &layout, &from, version).expect("install");
    assert_eq!(report.size_bytes, std::fs::metadata(&from).unwrap().len());
    assert!(winblast0::core::trust::is_protected_program(&layout.exe), "only administrators can change the copy");
    let lnk = std::fs::read(&layout.shortcut).expect("shortcut");
    assert_eq!(&lnk[..4], &[0x4c, 0, 0, 0], "a shell link file");
    let exe = layout.exe.display().to_string();
    assert_eq!(reg_query("DisplayName").as_deref(), Some("WinBlast Optimizer"));
    assert_eq!(reg_query("DisplayVersion").as_deref(), Some(version));
    assert_eq!(reg_query("Publisher").as_deref(), Some("Konstrukturmx"));
    assert_eq!(reg_query("InstallLocation"), Some(layout.dir().display().to_string()));
    assert_eq!(reg_query("DisplayIcon"), Some(format!("{exe},0")));
    assert_eq!(reg_query("UninstallString"), Some(format!("\"{exe}\" uninstall")));
    assert_eq!(reg_query("QuietUninstallString"), Some(format!("\"{exe}\" uninstall /quiet")));
    assert_eq!(reg_query("NoModify").as_deref(), Some("0x1"));
    assert_eq!(reg_query("NoRepair").as_deref(), Some("0x1"));
    let kb = report.size_bytes.div_ceil(1024);
    assert_eq!(reg_query("EstimatedSize"), Some(format!("{kb:#x}")));

    installer::install(&backend, &layout, &from, version).expect("install again");
    assert_eq!(reg_query("DisplayVersion").as_deref(), Some(version));

    winblast0::core::autostart::set_enabled(true).expect("start-up task on");
    let data_before = layout.data_dir.is_dir();
    let report = installer::uninstall(&backend, &layout, UninstallOptions::default()).expect("uninstall");
    eprintln!("{report:?}");
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert!(report.tasks_removed >= 1);
    assert_eq!(winblast0::core::autostart::state().unwrap(), winblast0::core::autostart::AutostartState::Off);
    assert!(!entry_exists(), "uninstall entry gone");
    assert!(!layout.shortcut.exists(), "shortcut gone");
    assert_eq!(report.program, Removal::Removed { parked: 0 }, "nothing ran from the folder");
    assert!(!layout.dir().exists(), "program folder gone");
    assert_eq!(layout.data_dir.is_dir(), data_before, "the undo history stays");

    let again = installer::uninstall(&backend, &layout, UninstallOptions::default()).expect("uninstall again");
    assert!(again.problems.is_empty() && !again.entry_removed && again.program == Removal::Absent);
}

/// The way Windows' Apps list runs it: the installed copy starts `uninstall /quiet` itself. The
/// running file cannot be deleted, so it is moved to TEMP and left to Windows for the next
/// restart, and the folder is gone at once. Installing again before that restart works (the
/// pending delete names the moved file, not the folder).
#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "changes Program Files and HKLM; VM only")]
fn vm_the_installed_copy_uninstalls_itself() {
    if !guard() {
        return;
    }
    let from = std::env::current_exe().unwrap().with_file_name("winblast0.exe");
    assert!(from.is_file(), "winblast0.exe must be next to the test program");
    let backend = RealBackend;
    let layout = backend.install_layout().expect("layout");
    installer::install(&backend, &layout, &from, env!("CARGO_PKG_VERSION")).expect("install");
    let state = installer::state(&backend, &layout, &from);
    assert!(matches!(state, InstallState::Installed { running_installed: false, .. }), "{state:?}");

    let status = Command::new(&layout.exe).args(["uninstall", "/quiet"]).status().expect("start the installed copy");
    eprintln!("exit {status:?}");
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(status.code(), Some(0));
    assert!(!entry_exists() && !layout.shortcut.exists());
    assert!(!layout.dir().exists(), "program folder gone");
    let pending = pending_restart_paths();
    eprintln!("pending at restart: {pending:?}");
    let parked: Vec<&String> = pending.iter().filter(|p| p.contains("WinBlast0-removed-")).collect();
    assert_eq!(parked.len(), 1, "the running copy was moved aside: {pending:?}");
    assert!(!installer::pending_delete_at_restart(&backend, layout.dir()));
    assert!(layout.data_dir.is_dir(), "quiet uninstall keeps the undo history");

    // Install again right away, then clean up.
    installer::install(&backend, &layout, &from, env!("CARGO_PKG_VERSION")).expect("install after uninstall");
    let r = installer::uninstall(&backend, &layout, UninstallOptions::default()).unwrap();
    assert!(r.problems.is_empty(), "{:?}", r.problems);
}

/// Deleting the data: the undo history, logs and settings folders are removed (files still held
/// open are left to the next restart) and nothing outside them.
#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "changes Program Files and HKLM; VM only")]
fn vm_uninstall_can_delete_the_data() {
    if !guard() {
        return;
    }
    let backend = RealBackend;
    let layout = backend.install_layout().expect("layout");
    installer::install(&backend, &layout, &program_to_install(), env!("CARGO_PKG_VERSION")).expect("install");
    let program_data = layout.data_dir.parent().map(Path::to_path_buf).unwrap();
    let neighbours = |dir: &Path| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        v.retain(|n| !n.eq_ignore_ascii_case("WinBlast0"));
        v.sort();
        v
    };
    let before = neighbours(&program_data);
    let report = installer::uninstall(&backend, &layout, UninstallOptions { keep_data: false }).expect("uninstall");
    eprintln!("{report:?}");
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert!(matches!(report.data, Some(Removal::Removed { .. }) | Some(Removal::AtRestart)));
    if report.data != Some(Removal::AtRestart) {
        assert!(!layout.data_dir.exists());
    }
    assert_eq!(neighbours(&program_data), before, "nothing else in ProgramData was touched");
}
