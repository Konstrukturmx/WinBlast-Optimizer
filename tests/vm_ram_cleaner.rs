//! RAM cleaner against real Windows: every memory area is emptied for real and the lists are read
//! before and after. Guarded three times: the "vm-tests" feature, WINBLAST_VM_AGGRESSIVE=1 and a VM
//! BIOS. Run only in the disposable test VM, elevated (the lists need SeProfileSingleProcessPrivilege).
//!
//! The old daily memory task of 1.x is created with schtasks.exe, removed through the undo
//! history and put back by undo; schtasks.exe reads the result back.

use std::process::Command;

use winblast0::backend::{RealBackend, SystemBackend};
use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::ram::{AreaRun, MemoryArea};
use winblast0::tools::automation::{remove_maintenance_task_recorded, MaintenanceTaskKind};
use winblast0::tools::ram_cleaner::{run_clean, WorkingSetTarget};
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
        "refusing to run on a non-VM host (SystemProductName = {bios:?})"
    );
    assert!(RealBackend.is_elevated(), "VM tests need an elevated token");
    true
}

/// Fill the standby list: read a fresh file twice (the second read comes from the cache). At most
/// 256 MB and a quarter of the free memory, in 1 MB pieces: one 256 MB write never got through the
/// Windows write cache in a VM with 22 MB free, and the test hung.
fn fill_standby() {
    use std::io::{Read, Write};
    let free = RealBackend.ram_snapshot().available.expect("available memory");
    let megabytes = ((free / 4) >> 20).min(256);
    assert!(megabytes >= 32, "the VM has only {} MB of free memory", free >> 20);
    let path = std::env::temp_dir().join("winblast_vm_ram_fill.bin");
    let mut piece = vec![0x5Au8; 1 << 20];
    let mut file = std::fs::File::create(&path).unwrap();
    for _ in 0..megabytes {
        file.write_all(&piece).unwrap();
    }
    file.sync_all().unwrap();
    drop(file);
    for _ in 0..2 {
        let mut file = std::fs::File::open(&path).unwrap();
        while file.read(&mut piece).unwrap() > 0 {}
    }
    let _ = std::fs::remove_file(&path);
}

#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "empties real memory lists; run only inside the test VM")]
fn vm_every_area_runs_and_the_lists_change() {
    if !guard() {
        return;
    }
    let b = RealBackend;
    let snap = b.ram_snapshot();
    assert!(snap.available.is_some() && snap.total.is_some());
    assert!(snap.standby.is_some() && snap.modified.is_some(), "lists readable elevated: {:?}", snap.lists_note);

    fill_standby();
    let r = run_clean(&b, &[MemoryArea::StandbyList], &WorkingSetTarget::All, &[], false);
    let a = &r.areas[0];
    assert_eq!(a.run, AreaRun::Done { pages_combined: None });
    assert!(
        a.after.standby.unwrap() < a.before.standby.unwrap() / 2,
        "standby list emptied: {:?} -> {:?}",
        a.before.standby,
        a.after.standby
    );

    fill_standby();
    let r = run_clean(&b, &[MemoryArea::StandbyLowPriority], &WorkingSetTarget::All, &[], false);
    assert_eq!(r.areas[0].run, AreaRun::Done { pages_combined: None });
    assert!(r.areas[0].after.standby_low.unwrap() <= r.areas[0].before.standby_low.unwrap());

    let r = run_clean(&b, &[MemoryArea::ModifiedList], &WorkingSetTarget::All, &[], false);
    assert_eq!(r.areas[0].run, AreaRun::Done { pages_combined: None });
    assert!(r.areas[0].after.modified.unwrap() <= r.areas[0].before.modified.unwrap().max(64 << 20));

    fill_standby();
    let r = run_clean(&b, &[MemoryArea::SystemFileCache], &WorkingSetTarget::All, &[], false);
    assert_eq!(r.areas[0].run, AreaRun::Done { pages_combined: None });
    assert!(r.areas[0].after.file_cache.unwrap() <= r.areas[0].before.file_cache.unwrap());

    let r = run_clean(&b, &[MemoryArea::CombinePages], &WorkingSetTarget::All, &[], false);
    match &r.areas[0].run {
        AreaRun::Done { pages_combined } => assert!(pages_combined.is_some()),
        AreaRun::Unsupported(why) => eprintln!("page combining not supported here: {why}"),
        other => panic!("page combining: {other:?}"),
    }
}

#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "trims real working sets; run only inside the test VM")]
fn vm_working_sets_shrink_and_protected_programs_are_left_alone() {
    if !guard() {
        return;
    }
    let b = RealBackend;
    // A program of our own to trim: a PowerShell that holds 200 MB.
    let mut child = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", "$b = New-Object byte[] 209715200; [Array]::Clear($b, 0, $b.Length); for ($i = 0; $i -lt $b.Length; $i += 4096) { $b[$i] = 1 }; Start-Sleep 60"])
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_secs(8));
    let procs = b.ram_processes().unwrap();
    let me = procs.iter().find(|p| p.pid == child.id()).cloned().expect("child listed");
    assert!(me.exe_path.as_deref().is_some_and(|p| p.to_lowercase().ends_with("powershell.exe")));
    assert!(me.working_set > 150 << 20, "child holds its memory: {}", me.working_set);

    let r = run_clean(
        &b,
        &[MemoryArea::WorkingSet],
        &WorkingSetTarget::One { pid: me.pid, exe_path: me.exe_path.clone() },
        &[],
        false,
    );
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(r.processes.len(), 1);
    let p = &r.processes[0];
    assert!(p.error.is_none(), "{:?}", p.error);
    assert!(p.ws_after.unwrap() < p.ws_before.unwrap() / 2, "{:?} -> {:?}", p.ws_before, p.ws_after);

    // csrss.exe is never trimmed, even when asked for by pid.
    let csrss = procs.iter().find(|p| p.name.eq_ignore_ascii_case("csrss.exe")).cloned().unwrap();
    let r = run_clean(
        &b,
        &[MemoryArea::WorkingSet],
        &WorkingSetTarget::One { pid: csrss.pid, exe_path: csrss.exe_path.clone() },
        &[],
        false,
    );
    assert!(matches!(r.areas[0].run, AreaRun::Failed(_)));
    assert!(r.processes.is_empty());
}

#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "reads WMI on the real system; run only inside the test VM")]
fn vm_checks_read_real_facts() {
    if !guard() {
        return;
    }
    let f = RealBackend.ram_facts();
    assert!(f.total_ram_mb.is_some_and(|m| m > 0));
    assert!(f.page_files.is_some(), "Win32_PageFileUsage answers (empty when off)");
    assert!(f.compression.is_some());
}

fn schtasks(args: &[&str]) -> (bool, String) {
    let out = Command::new("schtasks.exe").args(args).output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned())
}

#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "creates and removes a real scheduled task; run only inside the test VM")]
fn vm_the_old_memory_task_is_removed_and_undo_restores_it() {
    if !guard() {
        return;
    }
    let kind = MaintenanceTaskKind::DailyMemoryPurge;
    let name = kind.task_name();
    // The task as 1.x created it.
    let (ok, _) = schtasks(&[
        "/create", "/f", "/tn", name, "/tr", "powershell.exe -NoProfile -Command [System.GC]::Collect()", "/sc", "DAILY", "/st", "04:00", "/it",
    ]);
    assert!(ok, "old task created");
    let dir = std::env::temp_dir().join(format!("winblast_vm_ram_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = StateLedger::new(&dir.join("ledger.db")).unwrap();

    assert_eq!(remove_maintenance_task_recorded(&RealBackend, Some(&ledger), kind), Ok(true));
    assert!(!schtasks(&["/query", "/tn", name]).0, "removed");
    let entry = ledger.get_history().unwrap().into_iter().next().unwrap();
    assert!(entry.original_value.contains("04:00") || entry.original_value.contains("T04:00"));

    winblast0::executor::engine::rollback_entry_with(&entry, &ledger, &RealBackend).unwrap();
    let (ok, text) = schtasks(&["/query", "/tn", name, "/xml"]);
    assert!(ok, "undo registered it again");
    assert!(text.contains("powershell.exe"));
    let _ = schtasks(&["/delete", "/f", "/tn", name]);
    let _ = std::fs::remove_dir_all(&dir);
}
