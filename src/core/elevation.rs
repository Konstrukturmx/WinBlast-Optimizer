//! Token privilege verification for Administrator / UAC elevation.
//!
//! Uses Win32 `OpenProcessToken` + `GetTokenInformation` to inspect the
//! `TOKEN_ELEVATION` flag of the current process.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Check if the current process is running with elevated (Administrator) privileges.
pub fn is_elevated() -> bool {
    unsafe {
        let mut token_handle = HANDLE::default();
        let process = GetCurrentProcess();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token_handle).is_err() {
            return false;
        }

        let mut elevation = TOKEN_ELEVATION::default();
        let mut return_length = 0u32;
        let size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;

        let result = GetTokenInformation(
            token_handle,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut _),
            size,
            &mut return_length,
        );

        let _ = CloseHandle(token_handle);
        result.is_ok() && elevation.TokenIsElevated != 0
    }
}

/// Closes a Win32 handle on drop.
struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: the handle was returned by a successful Win32 call and is closed once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// User SID bytes of a process token.
fn token_user_sid(process: HANDLE) -> Option<Vec<u8>> {
    use windows::Win32::Security::{GetLengthSid, TokenUser, TOKEN_USER};
    let mut raw = HANDLE::default();
    // SAFETY: `process` is a valid process handle; `raw` receives an owned token handle.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut raw) }.ok()?;
    let token = OwnedHandle(raw);
    let mut len = 0u32;
    // SAFETY: the sizing call writes only `len`; it fails with "buffer too small" by design.
    let _ = unsafe { GetTokenInformation(token.0, TokenUser, None, 0, &mut len) };
    if (len as usize) < std::mem::size_of::<TOKEN_USER>() {
        return None;
    }
    // u64 elements keep the buffer aligned for TOKEN_USER.
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: `buf` holds at least `len` bytes. The SID pointer lies inside `buf`, which outlives
    // its use, and GetLengthSid returns the size of that SID.
    unsafe {
        GetTokenInformation(token.0, TokenUser, Some(buf.as_mut_ptr().cast()), len, &mut len).ok()?;
        let sid = (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        let n = GetLengthSid(sid) as usize;
        Some(std::slice::from_raw_parts(sid.0.cast::<u8>(), n).to_vec())
    }
}

/// The user SID of this process as text (`S-1-5-21-…`), or `None` when the token cannot be read.
pub fn current_user_sid_string() -> Option<String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::PSID;
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let mut sid = token_user_sid(unsafe { GetCurrentProcess() })?;
    let mut text = windows::core::PWSTR::null();
    // SAFETY: `sid` holds a valid SID copied from the token; `text` receives a LocalAlloc'ed
    // string that is freed below.
    unsafe {
        ConvertSidToStringSidW(PSID(sid.as_mut_ptr().cast()), &mut text).ok()?;
        let out = text.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        out
    }
}

/// True when this process runs as the user whose desktop it is on. `Some(false)` means it was
/// elevated with another account, so `HKCU` is not the signed-in user's. `None` = unknown (no
/// shell, or its token cannot be read).
pub fn is_session_user() -> Option<bool> {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    // SAFETY: a null shell window leaves `pid` 0, which is checked before use.
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    // SAFETY: the returned handle is owned and closed by OwnedHandle.
    let shell =
        OwnedHandle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?);
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let mine = token_user_sid(unsafe { GetCurrentProcess() })?;
    Some(mine == token_user_sid(shell.0)?)
}

/// Returns an error if the process is not elevated.
///
/// Call this early in startup to fail fast with a clear message.
#[allow(dead_code)]
pub fn check_elevation() -> crate::core::error::Result<()> {
    if !is_elevated() {
        return Err(crate::core::error::WinBlastError::ElevationRequired(
            "WinBlast0 must be run as Administrator to apply system tweaks.".to_string(),
        ));
    }
    Ok(())
}

/// Relaunches the current WinBlast0 application with elevated (Administrator) UAC privileges.
///
/// Triggers Windows User Account Control (UAC) elevation prompt and cleanly exits current standard instance.
pub fn relaunch_as_admin() -> Result<(), String> {
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed to get current executable path: {}", e))?;
    let raw_str = current_exe.to_string_lossy();
    let clean_str = crate::core::updater::clean_exe_path(&raw_str);

    // Native "runas" verb: no PowerShell console flash, no command-line quoting of the path.
    let file_w: Vec<u16> = clean_str.encode_utf16().chain(std::iter::once(0)).collect();
    let verb_w: Vec<u16> = "runas".encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: both buffers are NUL-terminated UTF-16 strings that outlive the call.
    let hinstance = unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(
            None,
            windows::core::PCWSTR(verb_w.as_ptr()),
            windows::core::PCWSTR(file_w.as_ptr()),
            crate::core::background::RESTARTED_ARG_W,
            None,
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW returns a value greater than 32 on success; a declined UAC prompt
    // (ERROR_CANCELLED) or a missing file comes back as a small error code.
    let code = hinstance.0 as usize;
    if code > 32 {
        std::process::exit(0);
    }
    Err(format!("UAC elevation request was canceled or failed (ShellExecute code {code})"))
}
