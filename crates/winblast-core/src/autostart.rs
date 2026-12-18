//! "Run at start-up": a Task Scheduler logon task for the signed-in user.
//!
//! WinBlast0 asks for administrator rights (`highestAvailable`), and Windows skips such programs
//! in the `Run` registry keys at sign-in. A logon task with "run with highest privileges" starts
//! it elevated without a UAC prompt. The task is registered through COM with its XML text, so no
//! file that another process could swap is involved. The program it starts is one that only
//! administrators can change ([`super::install`]). Its state is always read from Task Scheduler,
//! never from a stored flag.

/// Argument the task passes: start hidden in the tray.
pub const STARTUP_ARG: &str = "--startup";

/// Seconds Windows waits after sign-in before starting the task (lets the taskbar come up).
const DELAY_SECONDS: u32 = 10;

/// Task name for one user. The SID keeps the tasks of several accounts on one PC apart.
pub fn task_name(user_sid: &str) -> String {
    format!("WinBlast Optimizer start-up {user_sid}")
}

/// What Task Scheduler holds for this user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutostartState {
    Off,
    /// The task exists and starts this program file.
    On { command: String },
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

fn unescape_xml(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Task definition: at this user's sign-in, run `exe --startup` with highest privileges, on
/// battery too, without a time limit, at normal priority, never a second copy.
pub fn task_xml(exe: &str, user_sid: &str) -> String {
    let exe = escape_xml(exe);
    let sid = escape_xml(user_sid);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Author>WinBlast Optimizer</Author>
    <Description>Starts WinBlast Optimizer next to the clock when you sign in. Turn it off in WinBlast Optimizer, Settings.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{sid}</UserId>
      <Delay>PT{DELAY_SECONDS}S</Delay>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{sid}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <IdleSettings>
      <StopOnIdleEnd>false</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>{STARTUP_ARG}</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

/// The program a registered task starts (`<Command>` of its first action).
pub fn command_from_xml(xml: &str) -> Option<String> {
    let start = xml.find("<Command>")? + "<Command>".len();
    let len = xml[start..].find("</Command>")?;
    let raw = xml[start..start + len].trim();
    // Task Scheduler stores the path as entered; quotes are allowed around it.
    let raw = raw.trim_matches('"');
    (!raw.is_empty()).then(|| unescape_xml(raw))
}

/// The task points to a program file that no longer exists (WinBlast0 was moved).
pub fn needs_new_path(state: &AutostartState) -> bool {
    matches!(state, AutostartState::On { command } if !std::path::Path::new(command).is_file())
}

/// The task starts an older WinBlast0 than `ours` from another file: signing in would bring the
/// old version back.
pub fn starts_older_copy(command: &str, its_version: Option<[u16; 4]>, our_exe: &str, ours: [u16; 4]) -> bool {
    !command.eq_ignore_ascii_case(our_exe) && its_version.is_some_and(|v| v < ours)
}

/// "1.9.1" as a file version.
pub fn parse_version(s: &str) -> [u16; 4] {
    let mut out = [0u16; 4];
    for (slot, part) in out.iter_mut().zip(s.split('.')) {
        *slot = part.parse().unwrap_or(0);
    }
    out
}

/// File version from a program's version resource.
#[cfg(windows)]
pub fn file_version(path: &str) -> Option<[u16; 4]> {
    use windows::core::{w, HSTRING};
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };
    let path = HSTRING::from(path);
    // SAFETY: the buffer has the size Windows asked for, and the returned pointer lies inside it
    // and is read (unaligned) only when Windows says the whole structure is there.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).ok()?;
        let (mut info, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(data.as_ptr().cast(), w!("\\"), &mut info, &mut len).as_bool()
            || info.is_null()
            || (len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let v = std::ptr::read_unaligned(info.cast::<VS_FIXEDFILEINFO>());
        let word = |x: u32| [(x >> 16) as u16, x as u16];
        let ([a, b], [c, d]) = (word(v.dwFileVersionMS), word(v.dwFileVersionLS));
        Some([a, b, c, d])
    }
}

#[cfg(windows)]
mod sys {
    use super::{command_from_xml, task_name, task_xml, AutostartState};
    use windows::core::BSTR;
    use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::TaskScheduler::{
        ITaskFolder, ITaskService, TaskScheduler, TASK_CREATE_OR_UPDATE, TASK_ENUM_HIDDEN, TASK_LOGON_INTERACTIVE_TOKEN,
    };
    use windows::Win32::System::Variant::VARIANT;

    const HRESULT_FILE_NOT_FOUND: i32 = 0x8007_0002u32 as i32;
    const HRESULT_PATH_NOT_FOUND: i32 = 0x8007_0003u32 as i32;

    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: balances the successful CoInitializeEx of this thread.
                unsafe { CoUninitialize() };
            }
        }
    }

    fn with_root<R>(f: impl FnOnce(&ITaskFolder) -> Result<R, String>) -> Result<R, String> {
        // SAFETY: COM is initialized for this thread and uninitialized by the guard.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr != S_OK && hr != S_FALSE && hr != RPC_E_CHANGED_MODE {
            return Err(format!("COM: {hr:?}"));
        }
        let _guard = ComGuard(hr == S_OK || hr == S_FALSE);
        // SAFETY: plain COM calls on interfaces owned by this function.
        unsafe {
            let service: ITaskService =
                CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message())?;
            let empty = VARIANT::default();
            service.Connect(&empty, &empty, &empty, &empty).map_err(|e| e.message())?;
            let root = service.GetFolder(&BSTR::from("\\")).map_err(|e| e.message())?;
            f(&root)
        }
    }

    fn sid() -> Result<String, String> {
        crate::elevation::current_user_sid_string().ok_or_else(|| "user SID not readable".to_string())
    }

    pub fn state() -> Result<AutostartState, String> {
        let name = task_name(&sid()?);
        with_root(|root| {
            // SAFETY: COM call on a valid folder interface.
            match unsafe { root.GetTask(&BSTR::from(name.as_str())) } {
                Ok(task) => {
                    // SAFETY: COM call on a valid task interface.
                    let xml = unsafe { task.Xml() }.map_err(|e| e.message())?.to_string();
                    Ok(AutostartState::On { command: command_from_xml(&xml).unwrap_or_default() })
                }
                Err(e) if e.code().0 == HRESULT_FILE_NOT_FOUND || e.code().0 == HRESULT_PATH_NOT_FOUND => {
                    Ok(AutostartState::Off)
                }
                Err(e) => Err(e.message()),
            }
        })
    }

    pub fn enable(exe: &str) -> Result<(), String> {
        let sid = sid()?;
        let name = task_name(&sid);
        let xml = task_xml(exe, &sid);
        with_root(|root| {
            let none = VARIANT::default();
            // SAFETY: COM call on a valid folder interface; every argument outlives the call.
            unsafe {
                root.RegisterTask(
                    &BSTR::from(name.as_str()),
                    &BSTR::from(xml.as_str()),
                    TASK_CREATE_OR_UPDATE.0,
                    &none,
                    &none,
                    TASK_LOGON_INTERACTIVE_TOKEN,
                    &none,
                )
            }
            .map(|_| ())
            .map_err(|e| e.message())
        })
    }

    /// XML of a task in the root folder; `Ok(None)` when there is none.
    pub fn root_task_xml(name: &str) -> Result<Option<String>, String> {
        with_root(|root| {
            // SAFETY: COM call on a valid folder interface.
            match unsafe { root.GetTask(&BSTR::from(name)) } {
                // SAFETY: COM call on a valid task interface.
                Ok(task) => Ok(Some(unsafe { task.Xml() }.map_err(|e| e.message())?.to_string())),
                Err(e) if e.code().0 == HRESULT_FILE_NOT_FOUND || e.code().0 == HRESULT_PATH_NOT_FOUND => Ok(None),
                Err(e) => Err(e.message()),
            }
        })
    }

    /// Register a task in the root folder from its XML, as the signed-in user.
    pub fn register_root_task_xml(name: &str, xml: &str) -> Result<(), String> {
        with_root(|root| {
            let none = VARIANT::default();
            // SAFETY: COM call on a valid folder interface; every argument outlives the call.
            unsafe {
                root.RegisterTask(
                    &BSTR::from(name),
                    &BSTR::from(xml),
                    TASK_CREATE_OR_UPDATE.0,
                    &none,
                    &none,
                    TASK_LOGON_INTERACTIVE_TOKEN,
                    &none,
                )
            }
            .map(|_| ())
            .map_err(|e| e.message())
        })
    }

    pub fn disable() -> Result<(), String> {
        let name = task_name(&sid()?);
        with_root(|root| {
            // SAFETY: COM call on a valid folder interface.
            match unsafe { root.DeleteTask(&BSTR::from(name.as_str()), 0) } {
                Ok(()) => Ok(()),
                Err(e) if e.code().0 == HRESULT_FILE_NOT_FOUND || e.code().0 == HRESULT_PATH_NOT_FOUND => Ok(()),
                Err(e) => Err(e.message()),
            }
        })
    }

    /// Delete the start-up tasks of every account on this PC (they all start the copy under
    /// Program Files). Returns how many there were.
    pub fn remove_all() -> Result<usize, String> {
        let prefix = task_name("");
        with_root(|root| {
            // SAFETY: COM calls on valid interfaces; the index VARIANT outlives each call.
            let names = unsafe {
                let tasks = root.GetTasks(TASK_ENUM_HIDDEN.0).map_err(|e| e.message())?;
                let count = tasks.Count().map_err(|e| e.message())?;
                let mut names = Vec::new();
                for i in 1..=count {
                    let task = tasks.get_Item(&VARIANT::from(i)).map_err(|e| e.message())?;
                    let name = task.Name().map_err(|e| e.message())?.to_string();
                    if name.starts_with(&prefix) {
                        names.push(name);
                    }
                }
                names
            };
            for name in &names {
                // SAFETY: COM call on a valid folder interface.
                match unsafe { root.DeleteTask(&BSTR::from(name.as_str()), 0) } {
                    Ok(()) => {}
                    Err(e) if e.code().0 == HRESULT_FILE_NOT_FOUND || e.code().0 == HRESULT_PATH_NOT_FOUND => {}
                    Err(e) => return Err(format!("{name}: {}", e.message())),
                }
            }
            Ok(names.len())
        })
    }
}

/// Uninstall: delete the start-up tasks of every account (see [`sys::remove_all`]).
#[cfg(windows)]
pub fn remove_all_tasks() -> Result<usize, String> {
    sys::remove_all()
}

#[cfg(not(windows))]
pub fn remove_all_tasks() -> Result<usize, String> {
    Ok(0)
}

/// XML of any task in the root folder of Task Scheduler (`Ok(None)` when it does not exist).
#[cfg(windows)]
pub fn root_task_xml(name: &str) -> Result<Option<String>, String> {
    sys::root_task_xml(name)
}

/// Register a task in the root folder from XML (puts back a removed task, exactly as it was).
#[cfg(windows)]
pub fn register_root_task_xml(name: &str, xml: &str) -> Result<(), String> {
    sys::register_root_task_xml(name, xml)
}

/// Read the task of the current user.
#[cfg(windows)]
pub fn state() -> Result<AutostartState, String> {
    sys::state()
}

/// Turn start-up on or off for the current user and read the result back.
#[cfg(windows)]
pub fn set_enabled(on: bool) -> Result<AutostartState, String> {
    if on {
        if crate::elevation::is_session_user() == Some(false) {
            return Err("WinBlast0 runs with another account than the one signed in".to_string());
        }
        let exe = super::install::protected_exe()?;
        sys::enable(&exe.to_string_lossy())?;
    } else {
        sys::disable()?;
    }
    sys::state()
}

/// Register the task for the current user with any program file (VM tests use it to point the
/// task at a file that does not exist).
#[cfg(windows)]
pub fn register_for(exe: &str) -> Result<AutostartState, String> {
    sys::enable(exe)?;
    sys::state()
}

/// At launch: a task that points to a program file that is gone, to an older WinBlast0, or to a
/// file other programs could replace is moved to a protected copy of this one. If that is not
/// possible, a task that starts a replaceable file elevated is removed rather than left.
#[cfg(windows)]
pub fn repair_path() -> Result<AutostartState, String> {
    let state = sys::state()?;
    let AutostartState::On { command } = &state else { return Ok(state) };
    if !crate::elevation::is_elevated() {
        return Ok(state);
    }
    let replaceable = !crate::trust::is_protected_program(std::path::Path::new(command));
    let older = std::env::current_exe().is_ok_and(|exe| {
        starts_older_copy(
            command,
            file_version(command),
            &exe.to_string_lossy(),
            parse_version(env!("CARGO_PKG_VERSION")),
        )
    });
    // Debug builds only take over a task that leads nowhere.
    let take_over = needs_new_path(&state) || (!cfg!(debug_assertions) && (older || replaceable));
    if !take_over {
        return Ok(state);
    }
    set_enabled(true).inspect_err(|_| {
        if replaceable {
            let _ = sys::disable();
        }
    })
}

#[cfg(not(windows))]
pub fn state() -> Result<AutostartState, String> {
    Ok(AutostartState::Off)
}

#[cfg(not(windows))]
pub fn set_enabled(_on: bool) -> Result<AutostartState, String> {
    Err("not supported".to_string())
}

#[cfg(not(windows))]
pub fn repair_path() -> Result<AutostartState, String> {
    Ok(AutostartState::Off)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_round_trips_the_program_path() {
        let exe = r#"D:\Tools & Apps\Win<Blast>\winblast0.exe"#;
        let xml = task_xml(exe, "S-1-5-21-1-2-3-1001");
        assert_eq!(command_from_xml(&xml).as_deref(), Some(exe));
        assert!(xml.contains("<Arguments>--startup</Arguments>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains("<UserId>S-1-5-21-1-2-3-1001</UserId>"));
        assert!(xml.contains("<LogonTrigger>"));
        assert!(xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
        assert!(xml.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
        assert!(!xml.contains("Tools & Apps"), "path must be escaped");
    }

    #[test]
    fn command_accepts_quotes_and_rejects_empty() {
        assert_eq!(command_from_xml(r#"<Command>"C:\a b\x.exe"</Command>"#).as_deref(), Some(r"C:\a b\x.exe"));
        assert_eq!(command_from_xml("<Command>  </Command>"), None);
        assert_eq!(command_from_xml("<Task/>"), None);
    }

    #[test]
    fn only_a_missing_program_needs_a_new_path() {
        assert!(!needs_new_path(&AutostartState::Off));
        let here = std::env::current_exe().unwrap().to_string_lossy().to_string();
        assert!(!needs_new_path(&AutostartState::On { command: here }));
        assert!(needs_new_path(&AutostartState::On { command: r"C:\no\such\dir\winblast0.exe".into() }));
    }

    #[test]
    fn the_task_follows_only_a_newer_copy_in_another_file() {
        let ours = parse_version("1.9.1");
        assert_eq!(ours, [1, 9, 1, 0]);
        let (old, new) = (r"D:\Programs\winblast0.exe", r"D:\New\winblast0.exe");
        assert!(starts_older_copy(old, Some([1, 9, 0, 0]), new, ours));
        assert!(!starts_older_copy(old, Some([1, 9, 1, 0]), new, ours), "same version stays");
        assert!(!starts_older_copy(old, Some([1, 10, 0, 0]), new, ours), "newer version stays");
        assert!(!starts_older_copy(old, None, new, ours), "unknown version stays");
        assert!(!starts_older_copy(r"d:\new\WINBLAST0.exe", Some([1, 9, 0, 0]), new, ours), "this file");
    }

    #[cfg(windows)]
    #[test]
    fn file_versions_are_read() {
        let v = file_version(r"C:\Windows\System32\kernel32.dll").expect("kernel32 has a version");
        assert!(v[0] >= 6, "{v:?}");
        assert_eq!(file_version(r"C:\no\such\file.exe"), None);
    }

    #[test]
    fn task_names_differ_per_user() {
        assert_ne!(task_name("S-1-5-21-1"), task_name("S-1-5-21-2"));
    }
}
