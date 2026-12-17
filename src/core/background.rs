//! Running in the background: power saving of the process and bringing the window back when
//! WinBlast0 is started a second time.

use std::sync::atomic::{AtomicBool, Ordering};

/// Set by a second start; the UI tick shows the window and clears it.
static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Argument of a WinBlast0 that replaces the running one (update, restart as administrator). It
/// waits for the old one to end instead of handing over to it.
pub const RESTARTED_ARG: &str = "--restarted";
#[cfg(windows)]
pub const RESTARTED_ARG_W: windows::core::PCWSTR = windows::core::w!("--restarted");

pub fn take_show_request() -> bool {
    SHOW_REQUESTED.swap(false, Ordering::AcqRel)
}

pub fn request_show() {
    SHOW_REQUESTED.store(true, Ordering::Release);
}

#[cfg(windows)]
const SHOW_EVENT: windows::core::PCWSTR = windows::core::w!("Local\\WinBlast0.Show");

/// First instance: wait for later starts.
#[cfg(windows)]
pub fn listen_for_second_start() {
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
    let Ok(event) = (unsafe { CreateEventW(None, false, false, SHOW_EVENT) }) else { return };
    let event = event.0 as usize;
    let _ = std::thread::Builder::new().name("wb0-second-start".into()).spawn(move || {
        let event = windows::Win32::Foundation::HANDLE(event as *mut _);
        // Waits without using CPU; ends with the process.
        while unsafe { WaitForSingleObject(event, INFINITE) }.0 == 0 {
            request_show();
        }
    });
}

/// Second instance: ask the first one to show its window. `false` = it could not be reached.
#[cfg(windows)]
pub fn show_first_instance() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
    unsafe {
        let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, SHOW_EVENT) else { return false };
        // This process was just started by the user, so it may pass the foreground on.
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let sent = SetEvent(event).is_ok();
        let _ = CloseHandle(event);
        sent
    }
}

/// Efficiency mode (EcoQoS) while nobody looks at the window; also gives unused memory back.
/// The priority class stays normal: Automatic has to react under full load.
#[cfg(windows)]
pub fn set_efficiency(on: bool) {
    use windows::Win32::System::Threading::{
        GetCurrentProcess, ProcessPowerThrottling, SetProcessInformation, SetProcessWorkingSetSize,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE,
    };
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        // Mask 0 = Windows decides again.
        ControlMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    unsafe {
        let _ = SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            std::ptr::addr_of!(state).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        if on {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
}

/// Window class of Slint's tray icon (`i-slint-core`, `system_tray/windows.rs`) and its icon id.
#[cfg(windows)]
const TRAY_CLASS: windows::core::PCWSTR = windows::core::w!("SlintSystemTrayWindow");
#[cfg(windows)]
const TRAY_UID: u32 = 1;

/// The hidden window behind a process's tray icon. Slint 1.19.1 made it a hidden top-level window
/// (so it hears `TaskbarCreated`); 1.19.0 used a message-only window. Both places are searched.
#[cfg(windows)]
fn tray_window(of: u32) -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, HWND_MESSAGE};
    for parent in [None, Some(HWND_MESSAGE)] {
        let mut after = None;
        // Bounded: other Slint programs may have such a window too.
        for _ in 0..256 {
            let Ok(h) = (unsafe { FindWindowExW(parent, after, TRAY_CLASS, None) }) else { break };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            if pid == of {
                return Some(h);
            }
            after = Some(h);
        }
    }
    None
}

#[cfg(windows)]
fn tray_icon_data(hwnd: windows::Win32::Foundation::HWND) -> windows::Win32::UI::Shell::NOTIFYICONDATAW {
    windows::Win32::UI::Shell::NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<windows::Win32::UI::Shell::NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        ..Default::default()
    }
}

/// Windows really has our tray icon. Slint tries to add it once and does not report a failure
/// (taskbar not up yet at sign-in), and its message-only window never hears that Explorer was
/// restarted, so the shell itself is asked: changing nothing succeeds only for a known icon.
#[cfg(windows)]
pub fn tray_icon_registered() -> bool {
    tray_icon_registered_for(std::process::id())
}

/// The same for another running WinBlast0 (the VM tests look at the real program).
#[cfg(windows)]
pub fn tray_icon_registered_for(pid: u32) -> bool {
    use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIM_MODIFY};
    tray_window(pid).is_some_and(|h| unsafe { Shell_NotifyIconW(NIM_MODIFY, &tray_icon_data(h)) }.as_bool())
}

#[cfg(not(windows))]
pub fn tray_icon_registered() -> bool {
    true
}

/// Take the icon away behind Slint's back, as an Explorer restart does (tests only).
#[cfg(windows)]
#[doc(hidden)]
pub fn drop_tray_icon_for_test() -> bool {
    use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIM_DELETE};
    tray_window(std::process::id()).is_some_and(|h| unsafe { Shell_NotifyIconW(NIM_DELETE, &tray_icon_data(h)) }.as_bool())
}

/// Bring the own top-level window to the front.
#[cfg(windows)]
pub fn focus_window() {
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE};
    if let Some(h) = crate::core::window_icon::main_window() {
        unsafe {
            // A window started minimized (e.g. from a hidden console) stays iconic otherwise.
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_request_is_taken_once() {
        request_show();
        assert!(take_show_request());
        assert!(!take_show_request());
    }

    /// Slint 1.19.1 moved its tray window from the message-only windows to hidden top-level ones;
    /// the old search looked only at message-only windows and re-added the icon every 3 s.
    #[cfg(windows)]
    #[test]
    fn the_tray_window_is_found_as_top_level_and_as_message_only() {
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, HWND_MESSAGE, WINDOW_EX_STYLE, WNDCLASSW,
            WS_OVERLAPPED,
        };
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        let instance = unsafe { GetModuleHandleW(None) }.expect("module").into();
        let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: TRAY_CLASS, ..Default::default() };
        unsafe { RegisterClassW(&class) };
        let me = std::process::id();
        let make = |parent: Option<HWND>| unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), TRAY_CLASS, None, WS_OVERLAPPED, 0, 0, 0, 0, parent, None, Some(instance), None)
                .expect("window")
        };
        for parent in [None, Some(HWND_MESSAGE)] {
            assert_eq!(tray_window(me), None, "no tray window yet");
            let h = make(parent);
            assert_eq!(tray_window(me), Some(h), "found with parent {parent:?}");
            unsafe { DestroyWindow(h) }.expect("destroy");
        }
        assert_eq!(tray_window(me), None);
    }

    #[cfg(windows)]
    #[test]
    fn efficiency_can_be_switched_back() {
        // Only this test process is affected.
        set_efficiency(true);
        set_efficiency(false);
    }
}
