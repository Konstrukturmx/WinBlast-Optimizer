//! Thin Win32 wrappers for the agent's pipe: creating instances with a restricted security
//! descriptor, reading facts about the other end, and pipe I/O (blocking on the agent's side,
//! with timeouts on the window's side). The decisions are in `checks.rs`.

use std::io;
use std::time::{Duration, Instant};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING,
    ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, WAIT_OBJECT_0,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FlushFileBuffers, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED,
    FILE_SHARE_NONE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
    GetNamedPipeClientSessionId, GetNamedPipeServerProcessId, ImpersonateNamedPipeClient, WaitNamedPipeW,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use super::checks::ClientFacts;

/// Access the window asks for when it opens the pipe: read, write data, read and write
/// attributes. Not `GENERIC_WRITE`: that includes `FILE_CREATE_PIPE_INSTANCE`, which the
/// security descriptor does not grant to the user (so nobody but the agent can add instances).
pub const CLIENT_ACCESS: u32 = 0x0012_019B;

/// Most pipe instances (connected windows) at once.
const MAX_INSTANCES: u32 = 8;
const BUFFER: u32 = 64 * 1024;

/// Closes a Win32 handle on drop.
pub struct Handle(pub HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: the handle came from a successful Win32 call and is closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

// SAFETY: a kernel handle may be used from any thread.
unsafe impl Send for Handle {}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last_error() -> io::Error {
    io::Error::last_os_error()
}

/// Windows session of this process.
pub fn current_session() -> Option<u32> {
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    let mut s = 0u32;
    // SAFETY: plain out-parameter.
    unsafe { ProcessIdToSessionId(std::process::id(), &mut s) }.ok()?;
    Some(s)
}

/// Full image path of a process, opened with limited query rights only.
pub fn process_image(pid: u32) -> Option<String> {
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: the returned handle is owned and closed by `Handle`.
    let h = Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?);
    let mut buf = vec![0u16; 32_768];
    let mut len = buf.len() as u32;
    // SAFETY: `buf` holds `len` UTF-16 units; the call writes at most that many.
    unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.ok()?;
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

/// This program's own exe path, as Windows reports it.
pub fn own_exe() -> Option<String> {
    process_image(std::process::id())
        .or_else(|| std::env::current_exe().ok().map(|p| p.to_string_lossy().into_owned()))
}

/// User SID of a token as text.
fn token_user_sid(token: HANDLE) -> Option<String> {
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_USER};
    let mut len = 0u32;
    // SAFETY: the sizing call writes only `len`; it fails with "buffer too small" by design.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut len) };
    if (len as usize) < std::mem::size_of::<TOKEN_USER>() {
        return None;
    }
    // u64 elements keep the buffer aligned for TOKEN_USER.
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    let mut text = PWSTR::null();
    // SAFETY: `buf` holds at least `len` bytes; the SID pointer lies inside `buf`, which outlives
    // its use; `text` is LocalAlloc'ed by the call and freed below.
    unsafe {
        GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr().cast()), len, &mut len).ok()?;
        let sid: PSID = (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        ConvertSidToStringSidW(sid, &mut text).ok()?;
        let out = text.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        out
    }
}

/// User SID of a process (limited query rights).
pub fn process_user_sid(pid: u32) -> Option<String> {
    use windows::Win32::System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: handles are owned and closed by `Handle`.
    let process = Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?);
    let mut raw = HANDLE::default();
    // SAFETY: valid process handle; `raw` receives an owned token handle.
    unsafe { OpenProcessToken(process.0, TOKEN_QUERY, &mut raw) }.ok()?;
    let token = Handle(raw);
    token_user_sid(token.0)
}

/// The user signed in to this session: the owner of the desktop shell (Explorer). With
/// Administrator Protection the agent itself runs under a separate hidden account, so its own
/// token is not the user. `None` when there is no shell or it cannot be read.
pub fn session_user_sid() -> Option<String> {
    use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    // SAFETY: a null shell window leaves `pid` 0, which is checked.
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    process_user_sid(pid)
}

/// User SID of this process.
pub fn own_user_sid() -> Option<String> {
    process_user_sid(std::process::id())
}

/// The pipe's security descriptor: full access for SYSTEM and Administrators; read, write data
/// and attributes for the session's user only. No Everyone, no Authenticated Users. Medium
/// integrity label (no write up) so the window, which runs at medium integrity, can write to it.
pub fn pipe_sddl(user_sid: &str) -> String {
    format!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x{CLIENT_ACCESS:08x};;;{user_sid})S:(ML;;NW;;;ME)")
}

/// A security descriptor built from SDDL, freed on drop.
pub struct PipeSecurity {
    sd: PSECURITY_DESCRIPTOR,
}

// SAFETY: the descriptor is immutable after creation and freed once.
unsafe impl Send for PipeSecurity {}
unsafe impl Sync for PipeSecurity {}

impl PipeSecurity {
    pub fn for_user(user_sid: &str) -> io::Result<Self> {
        use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
        let sddl = wide(&pipe_sddl(user_sid));
        let mut sd = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `sddl` is NUL-terminated and outlives the call; `sd` is LocalAlloc'ed by it.
        unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(PCWSTR(sddl.as_ptr()), SDDL_REVISION_1, &mut sd, None) }
            .map_err(|e| io::Error::other(format!("pipe security descriptor: {e}")))?;
        Ok(Self { sd })
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.sd.0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for PipeSecurity {
    fn drop(&mut self) {
        // SAFETY: allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW.
        unsafe {
            let _ = LocalFree(Some(HLOCAL(self.sd.0)));
        }
    }
}

/// Create one server instance of the pipe. `first` adds `FILE_FLAG_FIRST_PIPE_INSTANCE`: the
/// call fails when the name already exists (another agent, or someone squatting the name).
pub fn create_instance(name: &str, first: bool, security: &PipeSecurity) -> io::Result<Handle> {
    let w = wide(name);
    let sa = security.attributes();
    let mut open = PIPE_ACCESS_DUPLEX;
    if first {
        open |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    // SAFETY: `w` and `sa` (and the descriptor it points to) outlive the call.
    let h = unsafe {
        CreateNamedPipeW(
            PCWSTR(w.as_ptr()),
            open,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            MAX_INSTANCES,
            BUFFER,
            BUFFER,
            0,
            Some(&sa),
        )
    };
    if h.is_invalid() {
        return Err(last_error());
    }
    Ok(Handle(h))
}

/// Wait for a client on a server instance.
pub fn wait_for_client(h: &Handle) -> io::Result<()> {
    // SAFETY: valid pipe handle, synchronous call.
    match unsafe { ConnectNamedPipe(h.0, None) } {
        Ok(()) => Ok(()),
        Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => Ok(()),
        Err(e) => Err(io::Error::from_raw_os_error(e.code().0 & 0xFFFF)),
    }
}

/// RevertToSelf when dropped.
struct Revert;

impl Drop for Revert {
    fn drop(&mut self) {
        // SAFETY: ends the impersonation started by ImpersonateNamedPipeClient on this thread.
        unsafe {
            let _ = windows::Win32::Security::RevertToSelf();
        }
    }
}

/// User SID of the client's token, read by impersonating it (identification level is enough).
/// Windows allows this only after something was read from the pipe.
fn client_user_sid(h: &Handle) -> Option<String> {
    use windows::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};
    // SAFETY: valid pipe handle; the impersonation ends when `_revert` drops.
    unsafe { ImpersonateNamedPipeClient(h.0) }.ok()?;
    let _revert = Revert;
    let mut raw = HANDLE::default();
    // SAFETY: thread pseudo handle; `raw` receives an owned token (opened as self, so the agent's
    // own rights are used to open it).
    unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut raw) }.ok()?;
    let token = Handle(raw);
    token_user_sid(token.0)
}

/// Everything the agent checks about the process at the other end of a connected instance.
pub fn client_facts(h: &Handle) -> ClientFacts {
    let mut pid = 0u32;
    // SAFETY: plain out-parameters on a valid pipe handle.
    let pid_ok = unsafe { GetNamedPipeClientProcessId(h.0, &mut pid) }.is_ok();
    let mut session = 0u32;
    let session_ok = unsafe { GetNamedPipeClientSessionId(h.0, &mut session) }.is_ok();
    ClientFacts {
        pid,
        exe: if pid_ok { process_image(pid) } else { None },
        session: session_ok.then_some(session),
        user_sid: client_user_sid(h),
    }
}

/// The agent's end of one connection: blocking reads and writes. Disconnects on drop.
pub struct ServerPipe(pub Handle);

impl io::Read for ServerPipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut n = 0u32;
        // SAFETY: synchronous read into `buf` on a valid handle.
        match unsafe { ReadFile(self.0 .0, Some(buf), Some(&mut n), None) } {
            Ok(()) => Ok(n as usize),
            Err(e) if e.code() == ERROR_BROKEN_PIPE.to_hresult() => Ok(0),
            Err(e) => Err(io::Error::from_raw_os_error(e.code().0 & 0xFFFF)),
        }
    }
}

impl io::Write for ServerPipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut n = 0u32;
        // SAFETY: synchronous write from `buf` on a valid handle.
        unsafe { WriteFile(self.0 .0, Some(buf), Some(&mut n), None) }
            .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xFFFF))?;
        Ok(n as usize)
    }

    fn flush(&mut self) -> io::Result<()> {
        // SAFETY: valid handle; waits until the client has read what was written.
        unsafe { FlushFileBuffers(self.0 .0) }.map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xFFFF))
    }
}

impl Drop for ServerPipe {
    fn drop(&mut self) {
        // SAFETY: valid server instance; the handle itself is closed by `Handle`.
        unsafe {
            let _ = DisconnectNamedPipe(self.0 .0);
        }
    }
}

/// Open the pipe from the window. `NotFound` = no agent is listening. Waits up to `timeout`
/// while every instance is busy. The agent may only identify the window, not act as it.
pub fn open_client(name: &str, timeout: Duration) -> io::Result<Handle> {
    let w = wide(name);
    let deadline = Instant::now() + timeout;
    loop {
        // SAFETY: `w` outlives the call; the handle is owned by `Handle`.
        let res = unsafe {
            CreateFileW(
                PCWSTR(w.as_ptr()),
                CLIENT_ACCESS,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                None,
            )
        };
        match res {
            Ok(h) => return Ok(Handle(h)),
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => {
                return Err(io::Error::new(io::ErrorKind::NotFound, "no agent is listening"))
            }
            Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() => {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "the agent is busy"));
                }
                // SAFETY: `w` outlives the call.
                let _ = unsafe { WaitNamedPipeW(PCWSTR(w.as_ptr()), left.as_millis().clamp(1, u32::MAX as u128) as u32) };
            }
            Err(e) => return Err(io::Error::from_raw_os_error(e.code().0 & 0xFFFF)),
        }
    }
}

/// Process id of the pipe's server end.
pub fn server_pid(h: &Handle) -> Option<u32> {
    let mut pid = 0u32;
    // SAFETY: plain out-parameter on a valid pipe handle.
    unsafe { GetNamedPipeServerProcessId(h.0, &mut pid) }.ok()?;
    Some(pid)
}

/// The window's end of a connection: overlapped I/O that gives up at `deadline`.
pub struct ClientPipe {
    pub handle: Handle,
    pub deadline: Instant,
}

impl ClientPipe {
    fn io(&mut self, buf: *mut u8, len: usize, write: bool) -> io::Result<usize> {
        use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
        // SAFETY: the event handle is owned by `Handle`.
        let event = Handle(unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.map_err(|e| io::Error::other(e.to_string()))?);
        // SAFETY: zeroed OVERLAPPED is its documented initial state; it stays on this stack frame
        // until the operation has finished or been cancelled and waited for.
        let mut ov: OVERLAPPED = unsafe { std::mem::MaybeUninit::zeroed().assume_init() };
        ov.hEvent = event.0;
        let len32 = len.min(u32::MAX as usize) as u32;
        // SAFETY: `buf` is valid for `len` bytes for the whole operation (see above).
        let started = unsafe {
            if write {
                WriteFile(self.handle.0, Some(std::slice::from_raw_parts(buf, len32 as usize)), None, Some(&mut ov))
            } else {
                ReadFile(self.handle.0, Some(std::slice::from_raw_parts_mut(buf, len32 as usize)), None, Some(&mut ov))
            }
        };
        if let Err(e) = started {
            if e.code() != ERROR_IO_PENDING.to_hresult() {
                if e.code() == ERROR_BROKEN_PIPE.to_hresult() {
                    return Ok(0);
                }
                return Err(io::Error::from_raw_os_error(e.code().0 & 0xFFFF));
            }
        }
        let left = self.deadline.saturating_duration_since(Instant::now());
        let ms = left.as_millis().min(u32::MAX as u128 - 1) as u32;
        // SAFETY: valid event handle.
        let waited = unsafe { WaitForSingleObject(event.0, ms) };
        let mut n = 0u32;
        if waited != WAIT_OBJECT_0 {
            // SAFETY: cancel this operation, then wait until Windows is done with `ov` and `buf`.
            unsafe {
                let _ = CancelIoEx(self.handle.0, Some(&ov));
                let _ = GetOverlappedResult(self.handle.0, &ov, &mut n, true);
            }
            return Err(io::Error::new(io::ErrorKind::TimedOut, "the agent did not answer in time"));
        }
        // SAFETY: the operation has completed; `ov` is still alive.
        match unsafe { GetOverlappedResult(self.handle.0, &ov, &mut n, false) } {
            Ok(()) => Ok(n as usize),
            Err(e) if e.code() == ERROR_BROKEN_PIPE.to_hresult() => Ok(0),
            Err(e) => Err(io::Error::from_raw_os_error(e.code().0 & 0xFFFF)),
        }
    }
}

impl io::Read for ClientPipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.io(buf.as_mut_ptr(), buf.len(), false)
    }
}

impl io::Write for ClientPipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.io(buf.as_ptr().cast_mut(), buf.len(), true)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_descriptor_names_only_system_admins_and_the_user() {
        let sddl = pipe_sddl("S-1-5-21-1-2-3-1001");
        assert!(sddl.starts_with("D:P"), "protected DACL, nothing inherited: {sddl}");
        for ace in ["(A;;GA;;;SY)", "(A;;GA;;;BA)", ";;;S-1-5-21-1-2-3-1001)"] {
            assert!(sddl.contains(ace), "{sddl} lacks {ace}");
        }
        for open in [";;;WD)", ";;;AU)", ";;;BU)", ";;;AN)", ";;;IU)"] {
            assert!(!sddl.contains(open), "{sddl} grants {open}");
        }
        // The user may not create pipe instances (FILE_CREATE_PIPE_INSTANCE = 0x4).
        assert_eq!(CLIENT_ACCESS & 0x4, 0);
        // A real descriptor can be built from it.
        PipeSecurity::for_user(&own_user_sid().unwrap()).unwrap();
    }

    #[test]
    fn this_process_facts_can_be_read() {
        assert!(current_session().is_some());
        let me = own_exe().unwrap();
        assert!(super::super::checks::same_exe(&me, &std::env::current_exe().unwrap().to_string_lossy()));
        assert!(own_user_sid().unwrap().starts_with("S-1-"));
    }
}
