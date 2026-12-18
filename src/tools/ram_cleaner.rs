//! RAM cleaner (2.0 M3): the Windows calls behind `core::ram`, and [`run_clean`], which measures
//! every area before and after through the backend (so the sandbox can stand in for Windows).
//!
//! Cleaning empties lists Windows keeps for speed; it cannot be undone and does not need to be,
//! because Windows fills the lists again by itself. It is not recorded in the undo history, but it
//! takes the mutation lock like every other change.

use std::time::Instant;

use crate::backend::SystemBackend;
use crate::core::ram::{
    protection, AreaOutcome, AreaRun, CleanReport, MemoryArea, ProcessMemory, ProcessOutcome, Protection,
    ProtectionContext,
};

/// Which programs' working sets a clean trims.
#[derive(Debug, Clone)]
pub enum WorkingSetTarget {
    /// Every program that is not protected or excluded.
    All,
    /// One program ("Clean this program"), checked again by pid and full path.
    One { pid: u32, exe_path: Option<String> },
}

/// Clean `areas` (run order is [`MemoryArea::ALL`]) and measure each one before and after.
/// `automatic` never trims working sets, whatever is ticked.
pub fn run_clean(
    backend: &dyn SystemBackend,
    areas: &[MemoryArea],
    target: &WorkingSetTarget,
    excluded: &[String],
    automatic: bool,
) -> CleanReport {
    let _lock = crate::executor::engine::mutation_guard();
    let start = Instant::now();
    let mut report = CleanReport { automatic, before: backend.ram_snapshot(), ..Default::default() };
    for area in MemoryArea::ALL.into_iter().filter(|a| areas.contains(a)) {
        if area == MemoryArea::WorkingSet && automatic {
            continue;
        }
        let t = Instant::now();
        let before = backend.ram_snapshot();
        let run = if area == MemoryArea::WorkingSet {
            trim_working_sets(backend, target, excluded, &mut report.processes)
        } else {
            backend.ram_run_area(area)
        };
        let after = backend.ram_snapshot();
        report.areas.push(AreaOutcome { area, run, before, after, duration_ms: t.elapsed().as_millis() as u64 });
    }
    report.after = backend.ram_snapshot();
    report.duration_ms = start.elapsed().as_millis() as u64;
    report
}

fn trim_working_sets(
    backend: &dyn SystemBackend,
    target: &WorkingSetTarget,
    excluded: &[String],
    out: &mut Vec<ProcessOutcome>,
) -> AreaRun {
    let procs = match backend.ram_processes() {
        Ok(p) => p,
        Err(e) => return AreaRun::Failed(e),
    };
    let ctx = ProtectionContext { own_pid: std::process::id(), foreground_pid: backend.ram_foreground_pid(), excluded };
    let chosen: Vec<&ProcessMemory> = procs
        .iter()
        .filter(|p| protection(p, &ctx) == Protection::None)
        .filter(|p| match target {
            WorkingSetTarget::All => true,
            WorkingSetTarget::One { pid, exe_path } => p.pid == *pid && p.exe_path == *exe_path,
        })
        .collect();
    if let WorkingSetTarget::One { pid, .. } = target {
        if chosen.is_empty() {
            let why = match procs.iter().find(|p| p.pid == *pid) {
                Some(p) => format!("{} is protected or excluded", p.name),
                None => format!("process {pid} is no longer running"),
            };
            return AreaRun::Failed(why);
        }
    }
    let errors: Vec<(u32, String)> =
        chosen.iter().filter_map(|p| backend.ram_trim_process(p.pid, p.exe_path.as_deref()).err().map(|e| (p.pid, e))).collect();
    let after = backend.ram_processes().ok();
    for p in &chosen {
        let error = errors.iter().find(|(pid, _)| *pid == p.pid).map(|(_, e)| e.clone());
        let ws_after = after.as_ref().and_then(|a| a.iter().find(|q| q.pid == p.pid && q.exe_path == p.exe_path)).map(|q| q.working_set);
        out.push(ProcessOutcome { pid: p.pid, name: p.name.clone(), ws_before: Some(p.working_set), ws_after, error });
    }
    // Largest change first, so the result shows what mattered.
    out.sort_by_key(|o| std::cmp::Reverse(o.ws_before.unwrap_or(0).saturating_sub(o.ws_after.unwrap_or(u64::MAX))));
    if !chosen.is_empty() && errors.len() == chosen.len() {
        return AreaRun::Failed(errors[0].1.clone());
    }
    AreaRun::Done { pages_combined: None }
}

#[cfg(windows)]
pub use sys::{facts, foreground_pid, processes, run_area, snapshot, trim_process};

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;

    use windows::core::{s, w, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_NOT_ALL_ASSIGNED, HANDLE, LUID};
    use windows::Win32::Security::{
        AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES,
        TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::Memory::SetSystemFileCacheSize;
    use windows::Win32::System::SystemInformation::{GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO};
    use windows::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, SetProcessWorkingSetSize,
        PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    use crate::core::ram::{AreaRun, MemoryArea, MemoryModule, MemorySnapshot, PageFile, ProcessMemory, RamFacts};

    // NtQuerySystemInformation / NtSetSystemInformation classes and commands.
    const SYSTEM_PROCESS_INFORMATION: u32 = 5;
    const SYSTEM_FILE_CACHE_INFORMATION: u32 = 21;
    const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
    const SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION: u32 = 130;
    const MEMORY_FLUSH_MODIFIED_LIST: i32 = 3;
    const MEMORY_PURGE_STANDBY_LIST: i32 = 4;
    const MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST: i32 = 5;

    const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;
    const STATUS_INVALID_INFO_CLASS: i32 = 0xC000_0003_u32 as i32;
    const STATUS_NOT_SUPPORTED: i32 = 0xC000_00BB_u32 as i32;
    const STATUS_NOT_IMPLEMENTED: i32 = 0xC000_0002_u32 as i32;
    const STATUS_PRIVILEGE_NOT_HELD: i32 = 0xC000_0061_u32 as i32;
    const STATUS_ACCESS_DENIED: i32 = 0xC000_0022_u32 as i32;

    type NtQueryFn = unsafe extern "system" fn(u32, *mut c_void, u32, *mut u32) -> i32;
    type NtSetFn = unsafe extern "system" fn(u32, *mut c_void, u32) -> i32;

    fn nt_query() -> Option<NtQueryFn> {
        // SAFETY: ntdll is loaded in every process; the export has this signature.
        unsafe {
            let m = GetModuleHandleW(w!("ntdll.dll")).ok()?;
            GetProcAddress(m, s!("NtQuerySystemInformation")).map(|f| std::mem::transmute::<_, NtQueryFn>(f))
        }
    }

    fn nt_set() -> Option<NtSetFn> {
        // SAFETY: as above.
        unsafe {
            let m = GetModuleHandleW(w!("ntdll.dll")).ok()?;
            GetProcAddress(m, s!("NtSetSystemInformation")).map(|f| std::mem::transmute::<_, NtSetFn>(f))
        }
    }

    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: the handle is owned by this guard and closed once.
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    /// Enable one privilege in this process's token (only works when it is held, i.e. elevated).
    fn enable_privilege(name: PCWSTR) -> Result<(), String> {
        let mut raw = HANDLE::default();
        // SAFETY: plain token calls; the handle is closed by the guard.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut raw) }
            .map_err(|e| e.message())?;
        let token = Handle(raw);
        let mut luid = LUID::default();
        // SAFETY: `name` is a static wide string.
        unsafe { LookupPrivilegeValueW(None, name, &mut luid) }.map_err(|e| e.message())?;
        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
        };
        // SAFETY: `tp` lives for the call; no previous state is asked for.
        unsafe { AdjustTokenPrivileges(token.0, false, Some(&tp), 0, None, None) }.map_err(|e| e.message())?;
        // SAFETY: reads this thread's last error right after the call.
        if unsafe { GetLastError() } == ERROR_NOT_ALL_ASSIGNED {
            return Err("the privilege is not held (WinBlast runs without administrator rights)".into());
        }
        Ok(())
    }

    fn profile_privilege() -> Result<(), String> {
        enable_privilege(w!("SeProfileSingleProcessPrivilege"))
    }

    fn page_size() -> u64 {
        let mut si = SYSTEM_INFO::default();
        // SAFETY: fills the struct.
        unsafe { GetSystemInfo(&mut si) };
        u64::from(si.dwPageSize).max(4096)
    }

    /// One fixed-size query; `Err(status)` on failure.
    fn query_fixed<T: Default>(class: u32) -> Result<T, i32> {
        let q = nt_query().ok_or(STATUS_NOT_IMPLEMENTED)?;
        let mut v = T::default();
        let mut len = 0u32;
        // SAFETY: the buffer is a plain struct of the size passed.
        let st = unsafe { q(class, (&raw mut v).cast(), std::mem::size_of::<T>() as u32, &mut len) };
        if st < 0 {
            return Err(st);
        }
        Ok(v)
    }

    #[repr(C)]
    #[derive(Default)]
    struct MemoryListInfo {
        zero: usize,
        free: usize,
        modified: usize,
        modified_no_write: usize,
        bad: usize,
        by_priority: [usize; 8],
        repurposed: [usize; 8],
        modified_page_file: usize,
    }

    #[repr(C)]
    #[derive(Default)]
    struct FileCacheInfo {
        current_size: usize,
        peak_size: usize,
        page_fault_count: u32,
        minimum_ws: usize,
        maximum_ws: usize,
        current_size_incl_transition: usize,
        peak_size_incl_transition: usize,
        transition_repurpose_count: u32,
        flags: u32,
    }

    fn status_text(st: i32) -> String {
        match st {
            STATUS_PRIVILEGE_NOT_HELD | STATUS_ACCESS_DENIED => "needs administrator rights".into(),
            _ => format!("NTSTATUS 0x{:08X}", st as u32),
        }
    }

    pub fn snapshot() -> MemorySnapshot {
        let mut s = MemorySnapshot::default();
        let mut mem = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: fills the struct.
        if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
            s.total = Some(mem.ullTotalPhys);
            s.available = Some(mem.ullAvailPhys);
        }
        let page = page_size();
        if let Ok(fc) = query_fixed::<FileCacheInfo>(SYSTEM_FILE_CACHE_INFORMATION) {
            s.file_cache = Some(fc.current_size as u64);
        }
        let lists = profile_privilege().and_then(|_| {
            query_fixed::<MemoryListInfo>(SYSTEM_MEMORY_LIST_INFORMATION).map_err(status_text)
        });
        match lists {
            Ok(l) => {
                s.standby = Some(l.by_priority.iter().map(|p| *p as u64).sum::<u64>() * page);
                s.standby_low = Some(l.by_priority[0] as u64 * page);
                s.modified = Some((l.modified as u64 + l.modified_no_write as u64) * page);
            }
            Err(e) => s.lists_note = Some(e),
        }
        s
    }

    /// `SYSTEM_PROCESS_INFORMATION` up to `PrivatePageCount` (x64 and x86 layouts via repr(C)).
    #[repr(C)]
    struct SysProc {
        next_entry_offset: u32,
        number_of_threads: u32,
        working_set_private_size: i64,
        hard_fault_count: u32,
        number_of_threads_high_watermark: u32,
        cycle_time: u64,
        create_time: i64,
        user_time: i64,
        kernel_time: i64,
        image_name_length: u16,
        image_name_max: u16,
        image_name_buffer: *const u16,
        base_priority: i32,
        unique_process_id: usize,
        inherited_from: usize,
        handle_count: u32,
        session_id: u32,
        unique_process_key: usize,
        peak_virtual_size: usize,
        virtual_size: usize,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool: usize,
        quota_paged_pool: usize,
        quota_peak_non_paged_pool: usize,
        quota_non_paged_pool: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_page_count: usize,
    }

    fn exe_path(pid: u32) -> Option<String> {
        // SAFETY: plain query; the handle is closed by the guard.
        let h = Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?);
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: `buf` holds `len` u16s.
        unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.ok()?;
        Some(String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())]))
    }

    /// Every running process with its memory (no admin rights needed). Exe paths are filled
    /// where Windows gives them.
    pub fn processes() -> Result<Vec<ProcessMemory>, String> {
        let q = nt_query().ok_or("NtQuerySystemInformation is missing")?;
        // u64 storage keeps the entries 8-byte aligned.
        let mut buf: Vec<u64> = vec![0; 64 * 1024];
        let mut tries = 0;
        loop {
            let mut needed = 0u32;
            let bytes = (buf.len() * 8) as u32;
            // SAFETY: `buf` is `bytes` long.
            let st = unsafe { q(SYSTEM_PROCESS_INFORMATION, buf.as_mut_ptr().cast(), bytes, &mut needed) };
            if st == STATUS_INFO_LENGTH_MISMATCH && tries < 8 {
                tries += 1;
                let want = (needed as usize).max(bytes as usize * 2) + 64 * 1024;
                buf = vec![0; want / 8 + 1];
                continue;
            }
            if st < 0 {
                return Err(status_text(st));
            }
            break;
        }
        let total = buf.len() * 8;
        let base = buf.as_ptr().cast::<u8>();
        let mut out = Vec::new();
        let mut off = 0usize;
        while off + std::mem::size_of::<SysProc>() <= total {
            // SAFETY: the entry lies inside `buf` (checked above) and is 8-byte aligned.
            let e = unsafe { &*(base.add(off).cast::<SysProc>()) };
            let pid = e.unique_process_id as u32;
            let name = if e.image_name_buffer.is_null() || e.image_name_length == 0 {
                if pid == 0 { "System Idle Process".to_string() } else { String::new() }
            } else {
                let start = e.image_name_buffer as usize;
                let end = start + e.image_name_length as usize;
                if start < base as usize || end > base as usize + total {
                    String::new()
                } else {
                    // SAFETY: the name lies inside `buf` (checked just above).
                    String::from_utf16_lossy(unsafe {
                        std::slice::from_raw_parts(e.image_name_buffer, e.image_name_length as usize / 2)
                    })
                }
            };
            if pid != 0 {
                out.push(ProcessMemory {
                    pid,
                    name,
                    exe_path: None,
                    private_bytes: e.private_page_count as u64,
                    working_set: e.working_set_size as u64,
                    private_working_set: u64::try_from(e.working_set_private_size).ok(),
                });
            }
            if e.next_entry_offset == 0 {
                break;
            }
            off += e.next_entry_offset as usize;
        }
        for p in &mut out {
            if p.pid > 4 {
                p.exe_path = exe_path(p.pid);
            }
        }
        Ok(out)
    }

    pub fn foreground_pid() -> Option<u32> {
        // SAFETY: plain window queries.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_invalid() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            (pid != 0).then_some(pid)
        }
    }

    /// Empty one program's working set (the `EmptyWorkingSet` call: both limits set to -1). The
    /// path is read again first, so a reused process id is never trimmed by mistake.
    pub fn trim_process(pid: u32, expected_path: Option<&str>) -> Result<(), String> {
        // SAFETY: plain process calls; the handle is closed by the guard.
        let h = Handle(
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, pid) }
                .map_err(|e| e.message())?,
        );
        if let Some(want) = expected_path {
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            // SAFETY: `buf` holds `len` u16s.
            unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }
                .map_err(|e| e.message())?;
            let now = String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())]);
            if !now.eq_ignore_ascii_case(want) {
                return Err("the process id now belongs to another program".into());
            }
        }
        // SAFETY: valid handle with PROCESS_SET_QUOTA.
        unsafe { SetProcessWorkingSetSize(h.0, usize::MAX, usize::MAX) }.map_err(|e| e.message())
    }

    fn set_command(cmd: i32) -> AreaRun {
        if let Err(e) = profile_privilege() {
            return AreaRun::NoPrivilege(e);
        }
        let Some(set) = nt_set() else { return AreaRun::Unsupported("NtSetSystemInformation is missing".into()) };
        let mut c = cmd;
        // SAFETY: the command is a 4-byte integer, as the class expects.
        let st = unsafe { set(SYSTEM_MEMORY_LIST_INFORMATION, (&raw mut c).cast(), 4) };
        nt_result(st, None)
    }

    fn nt_result(st: i32, pages: Option<u64>) -> AreaRun {
        match st {
            s if s >= 0 => AreaRun::Done { pages_combined: pages },
            STATUS_INVALID_INFO_CLASS | STATUS_NOT_SUPPORTED | STATUS_NOT_IMPLEMENTED => {
                AreaRun::Unsupported(format!("not supported by this Windows (NTSTATUS 0x{:08X})", st as u32))
            }
            STATUS_PRIVILEGE_NOT_HELD | STATUS_ACCESS_DENIED => AreaRun::NoPrivilege(status_text(st)),
            s => AreaRun::Failed(status_text(s)),
        }
    }

    #[repr(C)]
    #[derive(Default)]
    struct CombineInfoEx {
        handle: usize,
        pages_combined: usize,
        flags: u32,
    }

    /// Run one system-wide area. The working set goes through [`trim_process`] instead.
    pub fn run_area(area: MemoryArea) -> AreaRun {
        match area {
            MemoryArea::WorkingSet => AreaRun::Failed("the working set is trimmed per program".into()),
            MemoryArea::StandbyList => set_command(MEMORY_PURGE_STANDBY_LIST),
            MemoryArea::StandbyLowPriority => set_command(MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST),
            MemoryArea::ModifiedList => set_command(MEMORY_FLUSH_MODIFIED_LIST),
            MemoryArea::SystemFileCache => {
                if let Err(e) = enable_privilege(w!("SeIncreaseQuotaPrivilege")) {
                    return AreaRun::NoPrivilege(e);
                }
                // SAFETY: -1/-1 asks Windows to empty the cache; no flags.
                match unsafe { SetSystemFileCacheSize(usize::MAX, usize::MAX, 0) } {
                    Ok(()) => AreaRun::Done { pages_combined: None },
                    Err(e) => AreaRun::Failed(e.message()),
                }
            }
            MemoryArea::CombinePages => {
                if let Err(e) = profile_privilege() {
                    return AreaRun::NoPrivilege(e);
                }
                let Some(set) = nt_set() else { return AreaRun::Unsupported("NtSetSystemInformation is missing".into()) };
                let mut info = CombineInfoEx::default();
                // SAFETY: the struct has the size and layout the class expects.
                let st = unsafe {
                    set(SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION, (&raw mut info).cast(), std::mem::size_of::<CombineInfoEx>() as u32)
                };
                nt_result(st, Some(info.pages_combined as u64))
            }
        }
    }

    fn num(v: &Option<String>) -> Option<u64> {
        v.as_deref()?.trim().parse().ok()
    }

    /// Read-only facts for the checks (WMI `root\cimv2`, the process list).
    pub fn facts() -> RamFacts {
        let mut f = RamFacts::default();
        let mut mem = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: fills the struct.
        if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
            f.total_ram_mb = Some(mem.ullTotalPhys / (1024 * 1024));
        }
        if let Some(wmi) = crate::hardware::wmi_lite::Wmi::connect("root\\cimv2") {
            f.modules = wmi.query("SELECT Speed, ConfiguredClockSpeed FROM Win32_PhysicalMemory", &["Speed", "ConfiguredClockSpeed"]).map(|rows| {
                rows.into_iter()
                    .map(|r| MemoryModule {
                        rated_mts: r.first().and_then(num).map(|v| v as u32),
                        configured_mts: r.get(1).and_then(num).map(|v| v as u32),
                    })
                    .collect()
            });
            f.slots = wmi
                .query("SELECT MemoryDevices FROM Win32_PhysicalMemoryArray WHERE Use = 3", &["MemoryDevices"])
                .map(|rows| rows.iter().filter_map(|r| r.first().and_then(num)).sum::<u64>() as u32)
                .filter(|n| *n > 0);
            f.page_files = wmi.query("SELECT Name, AllocatedBaseSize FROM Win32_PageFileUsage", &["Name", "AllocatedBaseSize"]).map(|rows| {
                rows.into_iter()
                    .map(|r| PageFile {
                        name: r.first().cloned().flatten().unwrap_or_default(),
                        allocated_mb: r.get(1).and_then(num).unwrap_or(0),
                    })
                    .collect()
            });
        }
        // The "Memory Compression" process runs exactly while compression is on.
        if let Ok(procs) = processes() {
            f.compression = Some(procs.iter().any(|p| p.name.eq_ignore_ascii_case("Memory Compression")));
        }
        f
    }
}

/// Task Scheduler XML of a task in the root folder (`Ok(None)` when it does not exist).
#[cfg(windows)]
pub fn task_xml(name: &str) -> Result<Option<String>, String> {
    crate::core::autostart::root_task_xml(name)
}

/// Register a task in the root folder again from its XML (undo of a removal).
#[cfg(windows)]
pub fn restore_task_xml(name: &str, xml: &str) -> Result<(), String> {
    crate::core::autostart::register_root_task_xml(name, xml)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::SandboxEnv;

    #[test]
    fn a_clean_measures_every_area_and_skips_protected_programs() {
        let env = SandboxEnv::new();
        let areas = [MemoryArea::WorkingSet, MemoryArea::ModifiedList, MemoryArea::StandbyList];
        let r = run_clean(&env, &areas, &WorkingSetTarget::All, &[], false);
        assert_eq!(r.areas.iter().map(|a| a.area).collect::<Vec<_>>(), areas.to_vec());
        assert!(r.areas.iter().all(|a| matches!(a.run, AreaRun::Done { .. })));
        let standby = r.areas.iter().find(|a| a.area == MemoryArea::StandbyList).unwrap();
        assert!(standby.before.standby.unwrap() > 0);
        assert_eq!(standby.after.standby, Some(0));
        assert!(r.after.available > r.before.available);
        let st = env.state_read();
        let trimmed = &st.ram.trimmed;
        assert!(!trimmed.is_empty());
        for pid in trimmed {
            let p = st.ram.processes.iter().find(|p| p.pid == *pid).unwrap();
            assert!(!crate::core::ram::CRITICAL_PROCESSES.contains(&p.name.to_lowercase().as_str()), "{}", p.name);
            assert!(!crate::core::ram::ANTI_CHEAT_PROCESSES.contains(&p.name.to_lowercase().as_str()), "{}", p.name);
            assert_ne!(Some(*pid), st.ram.foreground, "the program in front is left alone");
        }
        assert!(r.processes.iter().all(|p| p.ws_before.is_some() && p.ws_after.is_some()));
    }

    #[test]
    fn exclusions_hold_by_full_path() {
        let env = SandboxEnv::new();
        let game = env.state_read().ram.processes.iter().find(|p| p.name == "game.exe").cloned().unwrap();
        let excluded = vec![game.exe_path.clone().unwrap()];
        run_clean(&env, &[MemoryArea::WorkingSet], &WorkingSetTarget::All, &excluded, false);
        let st = env.state_read();
        assert!(!st.ram.trimmed.contains(&game.pid), "the excluded program is not trimmed");
        let copy = st.ram.processes.iter().find(|p| p.name == "game.exe" && p.pid != game.pid).unwrap();
        assert!(st.ram.trimmed.contains(&copy.pid), "a copy with the same name elsewhere is trimmed");
    }

    #[test]
    fn automatic_cleans_never_trim_working_sets() {
        let env = SandboxEnv::new();
        let r = run_clean(&env, &[MemoryArea::WorkingSet, MemoryArea::StandbyList], &WorkingSetTarget::All, &[], true);
        assert!(r.automatic);
        assert_eq!(r.areas.iter().map(|a| a.area).collect::<Vec<_>>(), vec![MemoryArea::StandbyList]);
        assert!(env.state_read().ram.trimmed.is_empty());
    }

    #[test]
    fn clean_this_program_trims_only_that_one() {
        let env = SandboxEnv::new();
        let p = env.state_read().ram.processes.iter().find(|p| p.name == "chrome.exe").cloned().unwrap();
        let r = run_clean(&env, &[MemoryArea::WorkingSet], &WorkingSetTarget::One { pid: p.pid, exe_path: p.exe_path.clone() }, &[], false);
        assert_eq!(env.state_read().ram.trimmed, vec![p.pid]);
        assert_eq!(r.processes.len(), 1);
        assert_eq!(r.processes[0].ws_after, Some(0));
        // A protected program is refused, not trimmed.
        let sys = env.state_read().ram.processes.iter().find(|p| p.name == "csrss.exe").cloned().unwrap();
        let r = run_clean(&env, &[MemoryArea::WorkingSet], &WorkingSetTarget::One { pid: sys.pid, exe_path: sys.exe_path }, &[], false);
        assert!(matches!(r.areas[0].run, AreaRun::Failed(_)));
        assert_eq!(env.state_read().ram.trimmed, vec![p.pid]);
    }

    #[test]
    fn an_unsupported_area_is_reported_and_the_others_still_run() {
        let env = SandboxEnv::new();
        env.state_write().ram.unsupported.push(MemoryArea::CombinePages);
        let r = run_clean(&env, &[MemoryArea::CombinePages, MemoryArea::StandbyList], &WorkingSetTarget::All, &[], false);
        assert!(matches!(r.areas[0].run, AreaRun::Unsupported(_)));
        assert!(matches!(r.areas[1].run, AreaRun::Done { .. }));
        assert!(r.any_failed());
    }

    #[test]
    fn without_admin_rights_the_lists_are_not_measured_and_not_cleaned() {
        let env = SandboxEnv::new();
        env.state_write().ram.no_privilege = true;
        let r = run_clean(&env, &[MemoryArea::StandbyList], &WorkingSetTarget::All, &[], false);
        assert!(matches!(r.areas[0].run, AreaRun::NoPrivilege(_)));
        assert_eq!(r.areas[0].before.standby, None);
        let text = crate::core::ram::report_lines(&r, crate::core::i18n::Language::English).join("\n");
        assert!(text.contains("administrator"), "{text}");
    }

    #[test]
    fn a_second_clean_finds_nothing_to_clean() {
        let env = SandboxEnv::new();
        run_clean(&env, &[MemoryArea::StandbyList], &WorkingSetTarget::All, &[], false);
        let r = run_clean(&env, &[MemoryArea::StandbyList], &WorkingSetTarget::All, &[], false);
        assert!(r.nothing_to_clean());
    }
}
