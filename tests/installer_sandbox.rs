//! Install and uninstall of WinBlast itself (`tools::installer`) against the sandbox: the
//! uninstall entry, idempotent install, uninstall removing exactly what install added, refusal of
//! an unsigned program file, "undo everything first" through the ledger, keep or delete the data.
//! The real thing runs in the VM only (`tests/vm_installer.rs`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use winblast0::backend::{SandboxEnv, SystemBackend};
use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::install::Removal;
use winblast0::core::risk::{load_embedded_rules, TweakAction, TweakDefinition};
use winblast0::executor::engine::apply_tweak_with;
use winblast0::tools::installer::{
    self, Answer, InstallLayout, InstallState, Question, UninstallOptions, UninstallOutcome, HIVE, UNINSTALL_KEY,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A sandbox with a "downloaded" signed program file outside Program Files.
fn setup() -> (SandboxEnv, InstallLayout, PathBuf) {
    let sbx = SandboxEnv::new();
    let layout = sbx.install_layout().expect("sandbox layout");
    let portable = sbx.temp_dir.path.join("Downloads").join("winblast0.exe");
    std::fs::create_dir_all(portable.parent().unwrap()).unwrap();
    std::fs::write(&portable, vec![0x4d; 300_000]).unwrap();
    sbx.inner.write().unwrap().install.signed.insert(portable.clone());
    (sbx, layout, portable)
}

/// Every file under the sandbox folder with its size.
fn files(root: &Path) -> BTreeMap<PathBuf, u64> {
    fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, u64>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.insert(p.clone(), std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, &mut out);
    out
}

/// Folders under the sandbox folder (to see that uninstall leaves no empty ones behind).
fn dirs(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                out.push(e.path());
                todo.push(e.path());
            }
        }
    }
    out.sort();
    out
}

fn text(sbx: &SandboxEnv, name: &str) -> Option<String> {
    sbx.reg_get_string(HIVE, UNINSTALL_KEY, name, None).map(|v| v.value)
}

#[test]
fn install_writes_the_uninstall_entry_from_the_copied_file() {
    let (sbx, layout, portable) = setup();
    assert_eq!(installer::state(&sbx, &layout, &portable), InstallState::NotInstalled);
    let report = installer::install(&sbx, &layout, &portable, VERSION).expect("install");
    assert_eq!(report.exe, layout.exe);
    assert_eq!(report.size_bytes, 300_000, "measured from the copied file");
    assert_eq!(std::fs::read(&layout.exe).unwrap(), std::fs::read(&portable).unwrap(), "a whole copy");
    assert!(layout.shortcut.is_file(), "Start menu shortcut");
    assert!(std::fs::read_to_string(&layout.shortcut).unwrap().starts_with(&layout.exe.display().to_string()));

    let exe = layout.exe.display().to_string();
    assert_eq!(text(&sbx, "DisplayName").as_deref(), Some("WinBlast Optimizer"));
    assert_eq!(text(&sbx, "DisplayVersion").as_deref(), Some(VERSION));
    assert_eq!(text(&sbx, "Publisher").as_deref(), Some("Konstrukturmx"));
    assert_eq!(text(&sbx, "InstallLocation"), Some(layout.dir().display().to_string()));
    assert_eq!(text(&sbx, "DisplayIcon"), Some(format!("{exe},0")));
    assert_eq!(text(&sbx, "UninstallString"), Some(format!("\"{exe}\" uninstall")));
    assert_eq!(text(&sbx, "QuietUninstallString"), Some(format!("\"{exe}\" uninstall /quiet")));
    assert_eq!(sbx.reg_get_dword(HIVE, UNINSTALL_KEY, "NoModify"), Some(1));
    assert_eq!(sbx.reg_get_dword(HIVE, UNINSTALL_KEY, "NoRepair"), Some(1));
    assert_eq!(sbx.reg_get_dword(HIVE, UNINSTALL_KEY, "EstimatedSize"), Some(293), "300,000 bytes in KB, rounded up");
    // Text values are REG_SZ, the flags REG_DWORD.
    assert_eq!(sbx.reg_get_raw(HIVE, UNINSTALL_KEY, "DisplayName").unwrap().reg_type, 1);
    assert_eq!(sbx.reg_get_raw(HIVE, UNINSTALL_KEY, "NoModify").unwrap().reg_type, 4);
    assert_eq!(
        installer::state(&sbx, &layout, &portable),
        InstallState::Installed { running_installed: false, version: Some(VERSION.into()) }
    );
    assert_eq!(
        installer::state(&sbx, &layout, &layout.exe),
        InstallState::Installed { running_installed: true, version: Some(VERSION.into()) }
    );
}

#[test]
fn installing_twice_changes_nothing_the_second_time() {
    let (sbx, layout, portable) = setup();
    installer::install(&sbx, &layout, &portable, VERSION).unwrap();
    let (reg, fs) = (sbx.registry_snapshot(), files(&sbx.temp_dir.path));
    installer::install(&sbx, &layout, &portable, VERSION).unwrap();
    assert_eq!(sbx.registry_snapshot(), reg);
    assert_eq!(files(&sbx.temp_dir.path), fs);
    // From the installed copy itself (Settings in the installed program): nothing is copied.
    installer::install(&sbx, &layout, &layout.exe, VERSION).unwrap();
    assert_eq!(sbx.registry_snapshot(), reg);
    assert_eq!(files(&sbx.temp_dir.path), fs);
}

#[test]
fn a_missing_part_is_put_back_by_installing_again() {
    let (sbx, layout, portable) = setup();
    installer::install(&sbx, &layout, &portable, VERSION).unwrap();
    std::fs::remove_file(&layout.shortcut).unwrap();
    sbx.reg_delete_value_literal(HIVE, UNINSTALL_KEY, "DisplayIcon").unwrap();
    installer::install(&sbx, &layout, &portable, VERSION).unwrap();
    assert!(layout.shortcut.is_file());
    assert!(text(&sbx, "DisplayIcon").is_some());
}

#[test]
fn uninstall_removes_exactly_what_install_added() {
    let (sbx, layout, portable) = setup();
    // Data that was there before (undo history, settings) and stays.
    std::fs::create_dir_all(&layout.data_dir).unwrap();
    std::fs::write(layout.data_dir.join("winblast0_ledger.db"), b"history").unwrap();
    let settings = layout.settings_dir.clone().unwrap();
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(settings.join("settings.json"), b"{}").unwrap();
    // Something else in the Start menu and the uninstall key's parent stays too.
    let other_link = layout.shortcut.with_file_name("Other.lnk");
    std::fs::create_dir_all(other_link.parent().unwrap()).unwrap();
    std::fs::write(&other_link, b"other").unwrap();
    // Windows' own folder.
    std::fs::create_dir_all(layout.dir().parent().unwrap()).unwrap();
    sbx.reg_set_string_literal(HIVE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Other", "DisplayName", "Other", false)
        .unwrap();
    let (reg, fs, folders) = (sbx.registry_snapshot(), files(&sbx.temp_dir.path), dirs(&sbx.temp_dir.path));

    installer::install(&sbx, &layout, &portable, VERSION).unwrap();
    sbx.inner.write().unwrap().install.startup_tasks = 1; // "Run at start-up" turned on afterwards
    let report = installer::uninstall(&sbx, &layout, UninstallOptions::default()).unwrap();
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(report.tasks_removed, 1);
    assert!(report.entry_removed);
    assert_eq!(report.shortcut, Removal::Removed { parked: 0 });
    assert_eq!(report.program, Removal::Removed { parked: 0 });
    assert_eq!((report.data, report.settings), (None, None), "kept by default");
    assert!(!report.needs_restart());

    assert_eq!(sbx.registry_snapshot(), reg, "registry as before the install");
    assert!(!sbx.reg_key_exists(HIVE, UNINSTALL_KEY));
    assert_eq!(files(&sbx.temp_dir.path), fs, "files as before the install");
    assert_eq!(dirs(&sbx.temp_dir.path), folders, "no folder left behind");
    assert_eq!(sbx.inner.read().unwrap().install.startup_tasks, 0);

    // Again: nothing to remove, nothing fails.
    let again = installer::uninstall(&sbx, &layout, UninstallOptions::default()).unwrap();
    assert!(again.problems.is_empty());
    assert_eq!((again.tasks_removed, again.entry_removed), (0, false));
    assert_eq!((again.shortcut, again.program), (Removal::Absent, Removal::Absent));
    assert_eq!(files(&sbx.temp_dir.path), fs);
}

#[test]
fn an_unsigned_program_file_is_refused_and_nothing_is_written() {
    let (sbx, layout, portable) = setup();
    sbx.inner.write().unwrap().install.signed.clear();
    let (reg, fs) = (sbx.registry_snapshot(), files(&sbx.temp_dir.path));
    let err = installer::install(&sbx, &layout, &portable, VERSION).unwrap_err();
    assert!(err.to_string().contains("not a signed"), "{err}");
    assert_eq!(sbx.registry_snapshot(), reg);
    assert!(!sbx.reg_key_exists(HIVE, UNINSTALL_KEY));
    assert_eq!(files(&sbx.temp_dir.path), fs);
    assert!(!layout.exe.exists() && !layout.shortcut.exists());
}

#[test]
fn a_failed_step_takes_back_what_the_install_added() {
    let (sbx, layout, portable) = setup();
    let (reg, fs) = (sbx.registry_snapshot(), files(&sbx.temp_dir.path));
    // The copy works, the shortcut fails: the Start menu folder is a file.
    std::fs::create_dir_all(layout.shortcut.parent().unwrap().parent().unwrap()).unwrap();
    std::fs::write(layout.shortcut.parent().unwrap(), b"not a folder").unwrap();
    let fs_blocked = files(&sbx.temp_dir.path);
    assert!(installer::install(&sbx, &layout, &portable, VERSION).is_err());
    assert_eq!(sbx.registry_snapshot(), reg);
    assert_eq!(files(&sbx.temp_dir.path), fs_blocked, "the copy was removed again");
    assert!(!layout.exe.exists());
    std::fs::remove_file(layout.shortcut.parent().unwrap()).unwrap();
    assert_eq!(files(&sbx.temp_dir.path), fs);
}

#[test]
fn install_needs_admin_and_waits_for_a_pending_restart() {
    let (sbx, layout, portable) = setup();
    sbx.inner.write().unwrap().elevated = false;
    assert!(installer::install(&sbx, &layout, &portable, VERSION).is_err());
    assert!(installer::uninstall(&sbx, &layout, UninstallOptions::default()).is_err());
    sbx.inner.write().unwrap().elevated = true;

    // An earlier uninstall left the folder to Windows for the next restart.
    let mut units: Vec<u16> = Vec::new();
    for s in [format!(r"\??\{}", layout.exe.display()), String::new(), format!(r"\??\{}", layout.dir().display()), String::new()] {
        units.extend(s.encode_utf16());
        units.push(0);
    }
    units.push(0);
    let hex: String = units.iter().flat_map(|u| u.to_le_bytes()).map(|b| format!("{b:02x}")).collect();
    let raw = winblast0::core::reg_helpers::RegRawSnapshot { reg_type: 7, hex_bytes: hex };
    sbx.reg_set_raw(HIVE, r"SYSTEM\CurrentControlSet\Control\Session Manager", "PendingFileRenameOperations", &raw).unwrap();
    assert!(installer::pending_delete_at_restart(&sbx, layout.dir()));
    let err = installer::install(&sbx, &layout, &portable, VERSION).unwrap_err();
    assert!(err.to_string().contains("restart"), "{err}");
    assert!(!sbx.reg_key_exists(HIVE, UNINSTALL_KEY));
}

#[test]
fn the_running_installed_copy_is_moved_aside_and_deleted_at_restart() {
    let (sbx, layout, portable) = setup();
    installer::install(&sbx, &layout, &portable, VERSION).unwrap();
    sbx.inner.write().unwrap().install.in_use.insert(layout.exe.clone());
    let report = installer::uninstall(&sbx, &layout, UninstallOptions::default()).unwrap();
    assert_eq!(report.program, Removal::Removed { parked: 1 });
    assert_eq!(report.parked(), 1);
    assert!(!layout.dir().exists(), "the folder is gone now");
    let st = sbx.inner.read().unwrap();
    assert_eq!(st.install.at_restart.len(), 1);
    assert!(st.install.at_restart[0].starts_with(&layout.park), "{:?}", st.install.at_restart);
}

#[test]
fn an_update_of_the_installed_copy_updates_the_entry() {
    let (sbx, layout, portable) = setup();
    installer::install(&sbx, &layout, &portable, "1.9.5").unwrap();
    // Not the installed copy: nothing to do.
    assert!(!installer::refresh_entry(&sbx, &layout, &portable, VERSION).unwrap());
    // The updater swapped the installed file for a bigger, newer one.
    std::fs::write(&layout.exe, vec![0u8; 2048 * 1024]).unwrap();
    assert!(installer::refresh_entry(&sbx, &layout, &layout.exe, "2.0.1").unwrap());
    assert_eq!(text(&sbx, "DisplayVersion").as_deref(), Some("2.0.1"));
    assert_eq!(sbx.reg_get_dword(HIVE, UNINSTALL_KEY, "EstimatedSize"), Some(2048));
    assert!(!installer::refresh_entry(&sbx, &layout, &layout.exe, "2.0.1").unwrap(), "only once");
}

/// A registry tweak with DWORD actions only, applied in the sandbox through the engine.
fn applied_tweak(sbx: &SandboxEnv, ledger: &StateLedger) -> (TweakDefinition, BTreeMap<String, String>) {
    let tweak = load_embedded_rules()
        .into_iter()
        .find(|t| {
            t.gpu_vendor.is_none()
                && t.prerequisites.is_empty()
                && !t.actions.is_empty()
                && t.actions.iter().all(|a| matches!(a, TweakAction::RegistryDword { .. }))
        })
        .expect("a DWORD-only tweak");
    sbx.seed_tweak_defaults_for_tweak(&tweak);
    {
        // A Windows the tweak applies to (as in tweak_sandbox_e2e).
        let build = tweak.os_req.max_build.map_or(26100, |m| m.min(26100)).max(tweak.os_req.min_build);
        let mut st = sbx.inner.write().unwrap();
        st.os_info.build_number = build;
        st.os_info.is_win11 = build >= 22000;
        st.os_info.edition = tweak.os_req.editions.first().cloned().unwrap_or_else(|| "Pro".into());
    }
    let seeded = sbx.registry_snapshot();
    apply_tweak_with(&tweak, ledger, sbx).expect("apply");
    assert_ne!(sbx.registry_snapshot(), seeded, "the tweak changed something");
    (tweak, seeded)
}

#[test]
fn undo_everything_first_runs_through_the_ledger() {
    let (sbx, layout, portable) = setup();
    let ledger_path = sbx.temp_dir.path.join("ProgramData").join("WinBlast0").join("winblast0_ledger.db");
    std::fs::create_dir_all(ledger_path.parent().unwrap()).unwrap();
    let ledger = StateLedger::new(&ledger_path).unwrap();
    let (tweak, seeded) = applied_tweak(&sbx, &ledger);
    let summary = installer::undo_summary(&ledger).unwrap();
    assert_eq!(summary.can_undo, tweak.actions.len());
    drop(ledger);
    installer::install(&sbx, &layout, &portable, VERSION).unwrap();

    let mut asked = Vec::new();
    let outcome = installer::run_uninstall(&sbx, &layout, &ledger_path, false, &mut |q| {
        asked.push(q.clone());
        Answer::Yes
    })
    .unwrap();
    assert_eq!(
        asked,
        vec![
            Question::Remove(summary),
            Question::UndoFirst(summary),
            Question::KeepData { open: 0 },
        ]
    );
    let UninstallOutcome::Done { report, undone } = outcome else { panic!("not done") };
    assert_eq!(undone, Some(tweak.actions.len()));
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    // Every value is back, and the history says so.
    let mut now = sbx.registry_snapshot();
    now.retain(|k, _| !k.contains(r"\uninstall\winblast0\"));
    assert_eq!(now, seeded);
    let ledger = StateLedger::new(&ledger_path).unwrap();
    assert_eq!(installer::undo_summary(&ledger).unwrap().can_undo, 0);
    assert!(ledger.get_history().unwrap().iter().all(|e| e.rolled_back));
}

#[test]
fn declining_the_undo_keeps_the_changes_and_cancel_keeps_everything() {
    let (sbx, layout, portable) = setup();
    let ledger_path = layout.data_dir.join("winblast0_ledger.db");
    std::fs::create_dir_all(&layout.data_dir).unwrap();
    let (_tweak, _) = applied_tweak(&sbx, &StateLedger::new(&ledger_path).unwrap());
    installer::install(&sbx, &layout, &portable, VERSION).unwrap();
    let (reg, fs) = (sbx.registry_snapshot(), files(&sbx.temp_dir.path));

    // "No" to removing at all, then "Cancel" at the undo question: nothing changes.
    for stop_at in 0..2 {
        let mut n = 0;
        let outcome = installer::run_uninstall(&sbx, &layout, &ledger_path, false, &mut |_| {
            n += 1;
            match (stop_at, n) {
                (0, _) => Answer::No,
                (_, 1) => Answer::Yes,
                _ => Answer::Cancel,
            }
        })
        .unwrap();
        assert_eq!(outcome, UninstallOutcome::Cancelled);
        assert_eq!(sbx.registry_snapshot(), reg);
        assert_eq!(files(&sbx.temp_dir.path), fs);
    }

    // Remove, but leave the changes: they stay, and so does the history (kept).
    let changed = sbx.registry_snapshot();
    let mut answers = [Answer::Yes, Answer::No, Answer::Yes].into_iter();
    let mut asked = Vec::new();
    let outcome = installer::run_uninstall(&sbx, &layout, &ledger_path, false, &mut |q| {
        asked.push(q.clone());
        answers.next().unwrap()
    })
    .unwrap();
    let UninstallOutcome::Done { undone: None, report } = outcome else { panic!("{outcome:?}") };
    assert_eq!(report.data, None);
    let open = installer::undo_summary(&StateLedger::new(&ledger_path).unwrap()).unwrap().can_undo;
    assert!(open > 0);
    assert_eq!(asked.last(), Some(&Question::KeepData { open }));
    let mut now = sbx.registry_snapshot();
    let mut was = changed.clone();
    now.retain(|k, _| !k.contains(r"\uninstall\winblast0\"));
    was.retain(|k, _| !k.contains(r"\uninstall\winblast0\"));
    assert_eq!(now, was, "the tweak's values stay");
    assert!(ledger_path.is_file(), "the history stays");
}

#[test]
fn the_data_and_settings_folders_are_kept_or_deleted_as_chosen() {
    for keep_data in [true, false] {
        let (sbx, layout, portable) = setup();
        std::fs::create_dir_all(layout.data_dir.join("logs")).unwrap();
        std::fs::write(layout.data_dir.join("logs").join("winblast0.log"), b"log").unwrap();
        let ledger_path = layout.data_dir.join("winblast0_ledger.db");
        drop(StateLedger::new(&ledger_path).unwrap());
        let settings = layout.settings_dir.clone().unwrap();
        std::fs::create_dir_all(&settings).unwrap();
        std::fs::write(settings.join("settings.json"), b"{}").unwrap();
        installer::install(&sbx, &layout, &portable, VERSION).unwrap();

        // Quiet uninstall never deletes the data.
        if keep_data {
            let outcome = installer::run_uninstall(&sbx, &layout, &ledger_path, true, &mut |_| panic!("quiet asks nothing")).unwrap();
            let UninstallOutcome::Done { report, undone: None } = outcome else { panic!("{outcome:?}") };
            assert_eq!(report.data, None);
            assert!(ledger_path.is_file() && settings.join("settings.json").is_file());
            continue;
        }
        let outcome = installer::run_uninstall(&sbx, &layout, &ledger_path, false, &mut |q| match q {
            Question::KeepData { .. } => Answer::No,
            _ => Answer::Yes,
        })
        .unwrap();
        let UninstallOutcome::Done { report, .. } = outcome else { panic!("{outcome:?}") };
        assert_eq!(report.data, Some(Removal::Removed { parked: 0 }));
        assert_eq!(report.settings, Some(Removal::Removed { parked: 0 }));
        assert!(!layout.data_dir.exists() && !settings.exists());
        assert!(!layout.dir().exists() && !sbx.reg_key_exists(HIVE, UNINSTALL_KEY));
    }
}

#[test]
fn data_inside_the_program_folder_is_kept_with_it() {
    let (sbx, mut layout, portable) = setup();
    // ProgramData could not be used: the history lives in Program Files\WinBlast0\data.
    layout.data_dir = layout.dir().join("data");
    installer::install(&sbx, &layout, &portable, VERSION).unwrap();
    std::fs::create_dir_all(&layout.data_dir).unwrap();
    std::fs::write(layout.data_dir.join("winblast0_ledger.db"), b"history").unwrap();
    std::fs::write(layout.exe.with_extension("exe.old"), b"old").unwrap();
    let report = installer::uninstall(&sbx, &layout, UninstallOptions { keep_data: true }).unwrap();
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert!(!layout.exe.exists() && !layout.exe.with_extension("exe.old").exists());
    assert!(layout.data_dir.join("winblast0_ledger.db").is_file(), "history kept");
    let report = installer::uninstall(&sbx, &layout, UninstallOptions { keep_data: false }).unwrap();
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert!(!layout.dir().exists());
}
