//! Native Windows window icon attacher.
//!
//! Windows applications built on top of windowing libraries like winit register a custom
//! window class with no default class icon (hIcon = NULL). Even if an `.ico` is embedded
//! in the PE executable via resource compiler (winres), Windows does not automatically apply
//! it to the live HWND title bar.
//!
//! This module resolves the top-level visible HWND of WinBlast0 and delivers `WM_SETICON`
//! messages for both `ICON_BIG` (32x32 for taskbar & Alt+Tab) and `ICON_SMALL` (16x16 for the
//! title bar), ensuring the official WinBlast0 lightning flame icon is permanently visible.

static EMBEDDED_ICON_BYTES: &[u8] = include_bytes!("../../../assets/winblast.ico");

/// The visible top-level window of this process.
#[cfg(windows)]
pub fn main_window() -> Option<windows::Win32::Foundation::HWND> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowLongW, GetWindowThreadProcessId, IsWindowVisible, GWL_EXSTYLE, WS_EX_TOOLWINDOW,
    };
    unsafe {
        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == GetCurrentProcessId() && IsWindowVisible(hwnd).as_bool() {
                let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                let is_tool = (style & WS_EX_TOOLWINDOW.0) != 0;
                if !is_tool {
                    *(lparam.0 as *mut HWND) = hwnd;
                    return BOOL(0); // Stop enumeration, window found
                }
            }
            BOOL(1) // Continue enumeration
        }

        let mut target_hwnd = HWND::default();
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut target_hwnd as *mut _ as isize));
        (!target_hwnd.is_invalid()).then_some(target_hwnd)
    }
}

#[cfg(windows)]
pub fn attach_window_icon() {
    unsafe {
        if let Some(target_hwnd) = main_window() {
            // Ensure window is cleanly maximized to full desktop work area (retaining standard frame & taskbar)
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                target_hwnd,
                windows::Win32::UI::WindowsAndMessaging::SW_MAXIMIZE,
            );
        }
    }
    set_window_icon();
}

/// Window that has its icon already.
#[cfg(windows)]
static ICON_SET_FOR: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// The big and the small icon, loaded once (0 = could not be loaded). Every window gets the same
/// handles: the window is made anew each time it comes back from the tray, and loading them per
/// window would leak two icon handles each time.
#[cfg(windows)]
static ICONS: std::sync::OnceLock<(isize, isize)> = std::sync::OnceLock::new();

#[cfg(windows)]
fn load_icons() -> (isize, isize) {
    use windows::core::PCWSTR;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{LoadImageW, IMAGE_ICON, LR_DEFAULTCOLOR, LR_LOADFROMFILE};
    unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        // 1. Primary: embedded PE resource ID 1 (placed by winres)
        let from_resource =
            |size: i32| LoadImageW(Some(hinstance.into()), PCWSTR(1 as _), IMAGE_ICON, size, size, LR_DEFAULTCOLOR).ok();
        let mut big = from_resource(32);
        let mut small = from_resource(16);
        // 2. Fallback: write the embedded icon bytes to %TEMP% and load the file
        if big.is_none() || small.is_none() {
            let temp_icon_path = std::env::temp_dir().join("winblast0_app_icon.ico");
            let _ = std::fs::write(&temp_icon_path, EMBEDDED_ICON_BYTES);
            let wpath: Vec<u16> = temp_icon_path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
            let from_file = |size: i32| {
                LoadImageW(None, PCWSTR(wpath.as_ptr()), IMAGE_ICON, size, size, LR_LOADFROMFILE | LR_DEFAULTCOLOR).ok()
            };
            big = big.or_else(|| from_file(32));
            small = small.or_else(|| from_file(16));
        }
        (big.map_or(0, |h| h.0 as isize), small.map_or(0, |h| h.0 as isize))
    }
}

/// Give the window its icon, without touching its size. `false` = no window yet.
#[cfg(windows)]
pub fn set_window_icon() -> bool {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, ICON_BIG, ICON_SMALL, WM_SETICON};

    unsafe {
        let Some(target_hwnd) = main_window() else { return false };
        let id = target_hwnd.0 as isize;
        if ICON_SET_FOR.swap(id, std::sync::atomic::Ordering::AcqRel) != id {
            let (big, small) = *ICONS.get_or_init(load_icons);
            for (kind, icon) in [(ICON_BIG, big), (ICON_SMALL, small)] {
                if icon != 0 {
                    SendMessageW(target_hwnd, WM_SETICON, Some(WPARAM(kind as _)), Some(LPARAM(icon)));
                }
            }
        }
    }
    true
}

#[cfg(not(windows))]
pub fn attach_window_icon() {}

#[cfg(not(windows))]
pub fn set_window_icon() -> bool {
    true
}
