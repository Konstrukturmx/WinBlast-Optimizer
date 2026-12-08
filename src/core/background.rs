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

    #[cfg(windows)]
    #[test]
    fn efficiency_can_be_switched_back() {
        // Only this test process is affected.
        set_efficiency(true);
        set_efficiency(false);
    }
}
