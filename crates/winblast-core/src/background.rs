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

/// Window class of the windows Slint's winit backend makes (winit's default class name).
#[cfg(windows)]
const APP_WINDOW_CLASS: windows::core::PCWSTR = windows::core::w!("Window Class");

/// How many native program windows (shown or hidden) the process `of` has. In the tray it is 0:
/// hiding the window destroys it together with its graphics device (see `ui_slint::bridge`).
#[cfg(windows)]
pub fn app_window_count_for(of: u32) -> usize {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};
    let mut after = None;
    let mut count = 0;
    // Bounded: other programs built on winit have such windows too.
    for _ in 0..4096 {
        let Ok(h) = (unsafe { FindWindowExW(None, after, APP_WINDOW_CLASS, None) }) else { break };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if pid == of {
            count += 1;
        }
        after = Some(h);
    }
    count
}

/// The same for this process.
#[cfg(windows)]
pub fn app_window_count() -> usize {
    app_window_count_for(std::process::id())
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
    if let Some(h) = crate::window_icon::main_window() {
        unsafe {
            // A window started minimized (e.g. from a hidden console) stays iconic otherwise.
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
        }
    }
}

/// Give the free memory of this process's heaps back to Windows. After the window and its
/// graphics device are gone in the tray, the heap keeps the freed blocks committed; this
/// coalesces them and decommits what it can. Only this process is affected, and later
/// allocations simply commit memory again.
#[cfg(windows)]
pub fn release_free_heap() -> bool {
    use windows::Win32::System::Memory::{
        GetProcessHeaps, HeapCompact, HeapOptimizeResources, HeapSetInformation, HEAP_FLAGS,
    };
    /// `HEAP_OPTIMIZE_RESOURCES_INFORMATION` (version 1, no flags).
    #[repr(C)]
    struct Optimize {
        version: u32,
        flags: u32,
    }
    let info = Optimize { version: 1, flags: 0 };
    // No heap handle: the caches of every heap of the process.
    let optimized = unsafe {
        HeapSetInformation(
            None,
            HeapOptimizeResources,
            Some(&info as *const Optimize as *const core::ffi::c_void),
            std::mem::size_of::<Optimize>(),
        )
    }
    .is_ok();
    let mut heaps = vec![Default::default(); 64];
    let count = (unsafe { GetProcessHeaps(&mut heaps) } as usize).min(heaps.len());
    for heap in &heaps[..count] {
        unsafe { HeapCompact(*heap, HEAP_FLAGS(0)) };
    }
    optimized
}

/// Where the window was and whether it was maximized, kept while it is destroyed in the tray.
/// `normal` is the restored rectangle (left, top, right, bottom) in workspace coordinates, as
/// `GetWindowPlacement` gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub normal: (i32, i32, i32, i32),
    pub maximized: bool,
}

/// Does a window with this `showCmd` and these flags come back maximized? A minimized window
/// that was maximized before has `WPF_RESTORETOMAXIMIZED`.
pub fn restores_maximized(show_cmd: u32, flags: u32) -> bool {
    const SW_SHOWMINIMIZED: u32 = 2;
    const SW_SHOWMAXIMIZED: u32 = 3;
    const WPF_RESTORETOMAXIMIZED: u32 = 2;
    show_cmd == SW_SHOWMAXIMIZED || (show_cmd == SW_SHOWMINIMIZED && flags & WPF_RESTORETOMAXIMIZED != 0)
}

/// Placement of the window `hwnd`; `None` when Windows does not give it.
#[cfg(windows)]
pub fn placement_of(hwnd: windows::Win32::Foundation::HWND) -> Option<Placement> {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowPlacement, WINDOWPLACEMENT};
    let mut p = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe { GetWindowPlacement(hwnd, &mut p) }.ok()?;
    let r = p.rcNormalPosition;
    (r.right > r.left && r.bottom > r.top).then_some(Placement {
        normal: (r.left, r.top, r.right, r.bottom),
        maximized: restores_maximized(p.showCmd, p.flags.0),
    })
}

/// Put the window `hwnd` back where `p` says and show it there.
#[cfg(windows)]
pub fn restore_placement_of(hwnd: windows::Win32::Foundation::HWND, p: Placement) -> bool {
    use windows::Win32::Foundation::{POINT, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPlacement, SW_SHOWMAXIMIZED, SW_SHOWNORMAL, WINDOWPLACEMENT, WINDOWPLACEMENT_FLAGS,
    };
    let (left, top, right, bottom) = p.normal;
    let wp = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        flags: WINDOWPLACEMENT_FLAGS(0),
        showCmd: (if p.maximized { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }).0 as u32,
        ptMinPosition: POINT { x: -1, y: -1 },
        ptMaxPosition: POINT { x: -1, y: -1 },
        rcNormalPosition: RECT { left, top, right, bottom },
    };
    unsafe { SetWindowPlacement(hwnd, &wp) }.is_ok()
}

/// Placement of the own window (shown or minimized); `None` without one.
#[cfg(windows)]
pub fn window_placement() -> Option<Placement> {
    crate::window_icon::main_window().and_then(placement_of)
}

/// Put the own window back; `false` while it does not exist yet.
#[cfg(windows)]
pub fn restore_window_placement(p: Placement) -> bool {
    crate::window_icon::main_window().is_some_and(|h| restore_placement_of(h, p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_maximized_window_comes_back_maximized() {
        // showCmd: 1 normal, 2 minimized, 3 maximized; flag 2 = WPF_RESTORETOMAXIMIZED.
        assert!(restores_maximized(3, 0));
        assert!(restores_maximized(2, 2), "minimized from maximized");
        assert!(!restores_maximized(2, 0), "minimized from a normal window");
        assert!(!restores_maximized(1, 2), "shown normally: the flag means nothing");
        assert!(!restores_maximized(1, 0));
    }

    /// The placement read before the window is destroyed in the tray puts a new window back to
    /// the same rectangle and state, and windows of the app's class are counted.
    #[cfg(windows)]
    #[test]
    fn a_new_window_gets_the_old_placement() {
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, ShowWindow, SW_HIDE, WINDOW_EX_STYLE,
            WNDCLASSW, WS_OVERLAPPEDWINDOW,
        };
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        let instance = unsafe { GetModuleHandleW(None) }.expect("module").into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: APP_WINDOW_CLASS,
            ..Default::default()
        };
        unsafe { RegisterClassW(&class) };
        let before = app_window_count();
        let make = || unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                APP_WINDOW_CLASS,
                None,
                WS_OVERLAPPEDWINDOW,
                40,
                50,
                400,
                300,
                None,
                None,
                Some(instance),
                None,
            )
            .expect("window")
        };
        let old = make();
        assert_eq!(app_window_count(), before + 1, "the window is counted");
        let saved = placement_of(old).expect("placement");
        assert_eq!(saved, Placement { normal: (40, 50, 440, 350), maximized: false });
        unsafe { DestroyWindow(old) }.expect("destroy");
        assert_eq!(app_window_count(), before, "a destroyed window is gone");

        for maximized in [false, true] {
            let new = make();
            let want = Placement { normal: (60, 70, 560, 470), maximized };
            assert!(restore_placement_of(new, want), "placement set");
            assert_eq!(placement_of(new), Some(want));
            // Never left on the screen of whoever runs the tests.
            let _ = unsafe { ShowWindow(new, SW_HIDE) };
            unsafe { DestroyWindow(new) }.expect("destroy");
        }
    }

    #[cfg(windows)]
    #[test]
    fn free_heap_memory_can_be_given_back() {
        let freed = vec![0u8; 8 << 20];
        drop(freed);
        assert!(release_free_heap());
    }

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
