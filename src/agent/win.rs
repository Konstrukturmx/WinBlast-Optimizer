//! Thin Win32 wrappers for the agent's pipe: creating instances with a restricted security
//! descriptor, reading facts about the other end, and pipe I/O. Both ends use overlapped I/O with
//! a deadline, so no read, write or wait for a client can block for ever. The decisions are in
//! `checks.rs`.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, ERROR_SUCCESS, HANDLE, HLOCAL, WAIT_OBJECT_0,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE,
    OPEN_EXISTING, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId, GetNamedPipeClientSessionId,
    GetNamedPipeServerProcessId, GetNamedPipeServerSessionId, ImpersonateNamedPipeClient, WaitNamedPipeW,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use super::checks::{ClientFacts, ServerFacts};

/// Access the window asks for when it opens the pipe: read, write data, read and write
/// attributes, read the security descriptor (the window checks the pipe's owner). Not
/// `GENERIC_WRITE`: that includes `FILE_CREATE_PIPE_INSTANCE`, which the security descriptor does
/// not grant to the user (so nobody but the agent can add instances).
pub const CLIENT_ACCESS: u32 = 0x0012_019B;

/// Most pipe instances (connected windows) at once.
const MAX_INSTANCES: u32 = 8;
const BUFFER: u32 = 64 * 1024;

/// Longest single wait inside an overlapped operation; the stop flag is checked in between.
const SLICE: Duration = Duration::from_millis(250);

/// SID of the local Administrators group.
pub const ADMINISTRATORS_SID: &str = "S-1-5-32-544";
/// SID of LocalSystem.
pub const SYSTEM_SID: &str = "S-1-5-18";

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

fn win_err(e: windows::core::Error) -> io::Error {
    io::Error::from_raw_os_error(e.code().0 & 0xFFFF)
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

/// A SID as text (`S-1-5-…`).
fn sid_text(sid: PSID) -> Option<String> {
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    let mut text = PWSTR::null();
    // SAFETY: `sid` points to a valid SID owned by the caller; `text` is LocalAlloc'ed by the
    // call and freed below.
    unsafe {
        ConvertSidToStringSidW(sid, &mut text).ok()?;
        let out = text.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        out
    }
}

/// One `GetTokenInformation` class read into an 8-byte aligned buffer.
fn token_info(token: HANDLE, class: windows::Win32::Security::TOKEN_INFORMATION_CLASS, min: usize) -> Option<Vec<u64>> {
    use windows::Win32::Security::GetTokenInformation;
    let mut len = 0u32;
    // SAFETY: the sizing call writes only `len`; it fails with "buffer too small" by design.
    let _ = unsafe { GetTokenInformation(token, class, None, 0, &mut len) };
    if (len as usize) < min {
        return None;
    }
    // u64 elements keep the buffer aligned for the token structures.
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: `buf` holds at least `len` bytes.
    unsafe { GetTokenInformation(token, class, Some(buf.as_mut_ptr().cast()), len, &mut len) }.ok()?;
    Some(buf)
}

/// User SID of a token as text.
fn token_user_sid(token: HANDLE) -> Option<String> {
    use windows::Win32::Security::{TokenUser, TOKEN_USER};
    let buf = token_info(token, TokenUser, std::mem::size_of::<TOKEN_USER>())?;
    // SAFETY: the buffer holds a TOKEN_USER whose SID pointer lies inside `buf`, alive here.
    sid_text(unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid })
}

/// The token's user is a member of the local Administrators group, enabled or not. A window of an
/// administrator under UAC carries the group as "deny only"; a standard user's token lacks it.
fn token_in_administrators(token: HANDLE) -> Option<bool> {
    use windows::Win32::Security::{TokenGroups, SID_AND_ATTRIBUTES, TOKEN_GROUPS};
    let buf = token_info(token, TokenGroups, std::mem::size_of::<TOKEN_GROUPS>())?;
    // SAFETY: the buffer holds a TOKEN_GROUPS with `GroupCount` entries following its header,
    // written by Windows inside `buf`; the SID pointers point into `buf` too.
    let groups: &[SID_AND_ATTRIBUTES] = unsafe {
        let g = &*buf.as_ptr().cast::<TOKEN_GROUPS>();
        std::slice::from_raw_parts(g.Groups.as_ptr(), g.GroupCount as usize)
    };
    Some(groups.iter().any(|g| sid_text(g.Sid).is_some_and(|s| s.eq_ignore_ascii_case(ADMINISTRATORS_SID))))
}

/// The token is elevated (full administrator token).
fn token_elevated(token: HANDLE) -> Option<bool> {
    use windows::Win32::Security::{TokenElevation, TOKEN_ELEVATION};
    let buf = token_info(token, TokenElevation, std::mem::size_of::<TOKEN_ELEVATION>())?;
    // SAFETY: the buffer holds a TOKEN_ELEVATION.
    Some(unsafe { (*buf.as_ptr().cast::<TOKEN_ELEVATION>()).TokenIsElevated } != 0)
}

/// A process's primary token (limited query rights), or `None`.
fn process_token(pid: u32) -> Option<Handle> {
    use windows::Win32::System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: handles are owned and closed by `Handle`.
    let process = Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?);
    let mut raw = HANDLE::default();
    // SAFETY: valid process handle; `raw` receives an owned token handle.
    unsafe { OpenProcessToken(process.0, TOKEN_QUERY, &mut raw) }.ok()?;
    Some(Handle(raw))
}

/// User SID of a process (limited query rights).
pub fn process_user_sid(pid: u32) -> Option<String> {
    token_user_sid(process_token(pid)?.0)
}

/// The user of this process is a member of Administrators (enabled or deny-only).
pub fn own_user_is_administrator() -> Option<bool> {
    token_in_administrators(process_token(std::process::id())?.0)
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

/// Create one server instance of the pipe (overlapped). `first` adds
/// `FILE_FLAG_FIRST_PIPE_INSTANCE`: the call fails when the name already exists (another agent,
/// or someone squatting the name).
pub fn create_instance(name: &str, first: bool, security: &PipeSecurity) -> io::Result<Handle> {
    let w = wide(name);
    let sa = security.attributes();
    let mut open = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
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

/// A manual-reset event and a zeroed `OVERLAPPED` that uses it.
fn overlapped() -> io::Result<(Handle, OVERLAPPED)> {
    use windows::Win32::System::Threading::CreateEventW;
    // SAFETY: the event handle is owned by `Handle`.
    let event = Handle(unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.map_err(|e| io::Error::other(e.to_string()))?);
    // SAFETY: zeroed OVERLAPPED is its documented initial state.
    let mut ov: OVERLAPPED = unsafe { std::mem::MaybeUninit::zeroed().assume_init() };
    ov.hEvent = event.0;
    Ok((event, ov))
}

/// Wait for a started overlapped operation on `handle`. Gives up at `deadline` (`None` = no
/// limit) or when `stop` is set: then the operation is cancelled and waited for, so Windows is
/// done with `ov` and the buffer before this returns.
fn finish(handle: HANDLE, event: &Handle, ov: &OVERLAPPED, deadline: Option<Instant>, stop: Option<&AtomicBool>) -> io::Result<u32> {
    use windows::Win32::System::Threading::WaitForSingleObject;
    let mut n = 0u32;
    loop {
        let slice = match deadline {
            Some(d) => d.saturating_duration_since(Instant::now()).min(SLICE),
            None => SLICE,
        };
        // SAFETY: valid event handle.
        if unsafe { WaitForSingleObject(event.0, slice.as_millis() as u32) } == WAIT_OBJECT_0 {
            break;
        }
        let late = deadline.is_some_and(|d| Instant::now() >= d);
        let stopped = stop.is_some_and(|s| s.load(Ordering::SeqCst));
        if late || stopped {
            // SAFETY: cancel this operation, then wait until Windows is done with `ov`.
            unsafe {
                let _ = CancelIoEx(handle, Some(ov));
                let _ = GetOverlappedResult(handle, ov, &mut n, true);
            }
            return Err(if stopped {
                io::Error::new(io::ErrorKind::Interrupted, "stopped")
            } else {
                io::Error::new(io::ErrorKind::TimedOut, "the other end did not answer in time")
            });
        }
    }
    // SAFETY: the operation has completed; `ov` is still alive.
    unsafe { GetOverlappedResult(handle, ov, &mut n, false) }.map_err(win_err)?;
    Ok(n)
}

/// Overlapped read or write of `len` bytes at `buf` that gives up at `deadline` or on `stop`.
/// A broken pipe reads as end of file.
fn timed_io(
    handle: HANDLE,
    buf: *mut u8,
    len: usize,
    write: bool,
    deadline: Option<Instant>,
    stop: Option<&AtomicBool>,
) -> io::Result<usize> {
    let (event, mut ov) = overlapped()?;
    let len32 = len.min(u32::MAX as usize) as u32;
    // SAFETY: `buf` is valid for `len` bytes for the whole operation: `finish` returns only once
    // Windows is done with it (completed, or cancelled and waited for).
    let started = unsafe {
        if write {
            WriteFile(handle, Some(std::slice::from_raw_parts(buf, len32 as usize)), None, Some(&mut ov))
        } else {
            ReadFile(handle, Some(std::slice::from_raw_parts_mut(buf, len32 as usize)), None, Some(&mut ov))
        }
    };
    if let Err(e) = started {
        if e.code() == ERROR_BROKEN_PIPE.to_hresult() {
            return Ok(0);
        }
        if e.code() != ERROR_IO_PENDING.to_hresult() {
            return Err(win_err(e));
        }
    }
    match finish(handle, &event, &ov, deadline, stop) {
        Ok(n) => Ok(n as usize),
        Err(e) if e.raw_os_error() == Some(ERROR_BROKEN_PIPE.0 as i32) => Ok(0),
        Err(e) => Err(e),
    }
}

/// Wait for a client on a server instance. `Ok(false)` when `stop` was set first.
pub fn wait_for_client(h: &Handle, stop: &AtomicBool) -> io::Result<bool> {
    let (event, mut ov) = overlapped()?;
    // SAFETY: valid overlapped pipe handle; `ov` lives until `finish` returns.
    match unsafe { ConnectNamedPipe(h.0, Some(&mut ov)) } {
        Ok(()) => return Ok(true),
        Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => return Ok(true),
        Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {}
        Err(e) => return Err(win_err(e)),
    }
    match finish(h.0, &event, &ov, None, Some(stop)) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(false),
        Err(e) => Err(e),
    }
}

/// What to do when `RevertToSelf` failed: the thread would go on with the client's identity, so
/// the agent ends at once (`abort`). Split out so a test can pass its own `abort`.
pub fn revert_or_abort(result: windows::core::Result<()>, abort: impl FnOnce()) {
    if let Err(e) = result {
        tracing::error!("agent: RevertToSelf failed ({e}); ending the process");
        abort();
    }
}

/// RevertToSelf when dropped; the process ends if that fails.
struct Revert;

impl Drop for Revert {
    fn drop(&mut self) {
        // SAFETY: ends the impersonation started by ImpersonateNamedPipeClient on this thread.
        revert_or_abort(unsafe { windows::Win32::Security::RevertToSelf() }, || std::process::abort());
    }
}

/// User SID of the client's token and whether that user is an administrator, read by
/// impersonating it (identification level is enough). Windows allows this only after something
/// was read from the pipe.
fn client_token_facts(h: &Handle) -> (Option<String>, Option<bool>) {
    use windows::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};
    // SAFETY: valid pipe handle; the impersonation ends when `_revert` drops.
    if unsafe { ImpersonateNamedPipeClient(h.0) }.is_err() {
        return (None, None);
    }
    let _revert = Revert;
    let mut raw = HANDLE::default();
    // SAFETY: thread pseudo handle; `raw` receives an owned token (opened as self, so the agent's
    // own rights are used to open it).
    if unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut raw) }.is_err() {
        return (None, None);
    }
    let token = Handle(raw);
    (token_user_sid(token.0), token_in_administrators(token.0))
}

/// Everything the agent checks about the process at the other end of a connected instance.
pub fn client_facts(h: &Handle) -> ClientFacts {
    let mut pid = 0u32;
    // SAFETY: plain out-parameters on a valid pipe handle.
    let pid_ok = unsafe { GetNamedPipeClientProcessId(h.0, &mut pid) }.is_ok();
    let mut session = 0u32;
    let session_ok = unsafe { GetNamedPipeClientSessionId(h.0, &mut session) }.is_ok();
    let (user_sid, administrator) = client_token_facts(h);
    ClientFacts {
        pid,
        exe: if pid_ok { process_image(pid) } else { None },
        session: session_ok.then_some(session),
        user_sid,
        administrator,
    }
}

/// Disconnect a server instance from its client, so it can wait for the next one.
pub fn disconnect(h: &Handle) {
    // SAFETY: valid server instance handle.
    unsafe {
        let _ = DisconnectNamedPipe(h.0);
    }
}

/// The agent's end of one connection: overlapped reads and writes that give up at `deadline`
/// (`None` = wait for the next request without limit) or when the agent stops. Disconnects on
/// drop and hands the instance back to the accept loop (`recycle`), so the pipe name never
/// vanishes while instances are cycled (a window would then think no agent runs). `flush` does
/// nothing: a reply is complete once written; [`ServerPipe::linger`] gives the window a bounded
/// time to read a last reply before the agent disconnects.
pub struct ServerPipe {
    handle: Option<Handle>,
    pub deadline: Option<Instant>,
    stop: Arc<AtomicBool>,
    recycle: Option<std::sync::mpsc::Sender<Handle>>,
}

impl ServerPipe {
    pub fn new(handle: Handle, stop: Arc<AtomicBool>) -> Self {
        Self { handle: Some(handle), deadline: None, stop, recycle: None }
    }

    /// Give the instance back through `tx` when the connection ends.
    pub fn recycled_to(mut self, tx: std::sync::mpsc::Sender<Handle>) -> Self {
        self.recycle = Some(tx);
        self
    }

    pub fn handle(&self) -> &Handle {
        self.handle.as_ref().expect("the handle lives until drop")
    }

    fn raw(&self) -> HANDLE {
        self.handle().0
    }

    /// Wait at most `within` for the window to close its end (it has read the last reply), so
    /// disconnecting does not throw that reply away.
    pub fn linger(mut self, within: Duration) {
        self.deadline = Some(Instant::now() + within);
        let mut buf = [0u8; 256];
        while let Ok(n) = io::Read::read(&mut self, &mut buf) {
            if n == 0 {
                break;
            }
        }
    }
}

impl io::Read for ServerPipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        timed_io(self.raw(), buf.as_mut_ptr(), buf.len(), false, self.deadline, Some(&self.stop))
    }
}

impl io::Write for ServerPipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        timed_io(self.raw(), buf.as_ptr().cast_mut(), buf.len(), true, self.deadline, Some(&self.stop))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for ServerPipe {
    fn drop(&mut self) {
        if let Some(h) = self.handle.take() {
            disconnect(&h);
            // Closed here if nobody takes it back (the agent is stopping).
            if let Some(tx) = &self.recycle {
                let _ = tx.send(h);
            }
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
            Err(e) => return Err(win_err(e)),
        }
    }
}

/// Owner of a kernel object (here: the pipe) as SID text.
fn object_owner(h: &Handle) -> Option<String> {
    use windows::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
    use windows::Win32::Security::OWNER_SECURITY_INFORMATION;
    let mut owner = PSID::default();
    let mut sd = PSECURITY_DESCRIPTOR::default();
    // SAFETY: valid handle opened with READ_CONTROL; `owner` points into `sd`, which is
    // LocalAlloc'ed by the call and freed below after the SID was copied out as text.
    unsafe {
        let status = GetSecurityInfo(h.0, SE_KERNEL_OBJECT, OWNER_SECURITY_INFORMATION, Some(&mut owner), None, None, None, Some(&mut sd));
        if status != ERROR_SUCCESS {
            return None;
        }
        let out = sid_text(owner);
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        out
    }
}

/// What the window reads about the server end of an opened pipe before it sends anything.
pub fn server_facts(h: &Handle) -> ServerFacts {
    let mut pid = 0u32;
    // SAFETY: plain out-parameters on a valid pipe handle.
    let pid_ok = unsafe { GetNamedPipeServerProcessId(h.0, &mut pid) }.is_ok();
    let mut session = 0u32;
    let session_ok = unsafe { GetNamedPipeServerSessionId(h.0, &mut session) }.is_ok();
    ServerFacts {
        pid,
        exe: if pid_ok { process_image(pid) } else { None },
        session: session_ok.then_some(session),
        owner_sid: object_owner(h),
        elevated: if pid_ok { process_token(pid).and_then(|t| token_elevated(t.0)) } else { None },
    }
}

/// The window's end of a connection: overlapped I/O that gives up at `deadline`.
pub struct ClientPipe {
    pub handle: Handle,
    pub deadline: Instant,
}

impl io::Read for ClientPipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        timed_io(self.handle.0, buf.as_mut_ptr(), buf.len(), false, Some(self.deadline), None)
    }
}

impl io::Write for ClientPipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        timed_io(self.handle.0, buf.as_ptr().cast_mut(), buf.len(), true, Some(self.deadline), None)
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
        // The user may not create pipe instances (FILE_CREATE_PIPE_INSTANCE = 0x4), but may read
        // the owner (READ_CONTROL = 0x20000) for the window's check of the server.
        assert_eq!(CLIENT_ACCESS & 0x4, 0);
        assert_ne!(CLIENT_ACCESS & 0x2_0000, 0);
        // A real descriptor can be built from it.
        PipeSecurity::for_user(&own_user_sid().unwrap()).unwrap();
    }

    #[test]
    fn this_process_facts_can_be_read() {
        assert!(current_session().is_some());
        let me = own_exe().unwrap();
        assert!(super::super::checks::same_exe(&me, &std::env::current_exe().unwrap().to_string_lossy()));
        assert!(own_user_sid().unwrap().starts_with("S-1-"));
        assert!(own_user_is_administrator().is_some());
    }

    #[test]
    fn a_failed_revert_ends_the_process() {
        let mut ended = false;
        revert_or_abort(Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_ACCESSDENIED)), || ended = true);
        assert!(ended);
        let mut ended = false;
        revert_or_abort(Ok(()), || ended = true);
        assert!(!ended);
    }

    fn test_pipe() -> (String, PipeSecurity, Handle) {
        let name = format!(r"\\.\pipe\WinBlast0-wintest-{}-{:?}", std::process::id(), std::thread::current().id());
        let security = PipeSecurity::for_user(&own_user_sid().unwrap()).unwrap();
        let server = create_instance(&name, true, &security).unwrap();
        (name, security, server)
    }

    #[test]
    fn reading_the_client_token_leaves_the_thread_as_itself() {
        use windows::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};
        let (name, _sec, server) = test_pipe();
        let stop = Arc::new(AtomicBool::new(false));
        let mut client = ClientPipe { handle: open_client(&name, Duration::from_secs(2)).unwrap(), deadline: Instant::now() + Duration::from_secs(5) };
        assert!(wait_for_client(&server, &stop).unwrap());
        io::Write::write_all(&mut client, b"x").unwrap();
        let mut pipe = ServerPipe::new(server, stop);
        pipe.deadline = Some(Instant::now() + Duration::from_secs(5));
        let mut one = [0u8; 1];
        io::Read::read_exact(&mut pipe, &mut one).unwrap();
        let facts = client_facts(pipe.handle());
        assert_eq!(facts.user_sid, own_user_sid());
        assert_eq!(facts.administrator, own_user_is_administrator());
        // No impersonation token is left on this thread.
        let mut raw = HANDLE::default();
        // SAFETY: thread pseudo handle; a token, if any, is closed by `Handle`.
        let left = unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut raw) };
        let _close = Handle(raw);
        assert!(left.is_err(), "the thread still impersonates the client");
    }

    #[test]
    fn reads_and_waits_give_up_at_the_deadline_or_on_stop() {
        let (name, _sec, server) = test_pipe();
        let stop = Arc::new(AtomicBool::new(false));
        let _client = open_client(&name, Duration::from_secs(2)).unwrap();
        assert!(wait_for_client(&server, &stop).unwrap());
        // A client that sends nothing: the read ends at the deadline.
        let mut pipe = ServerPipe::new(server, Arc::clone(&stop));
        pipe.deadline = Some(Instant::now() + Duration::from_millis(300));
        let started = Instant::now();
        let err = io::Read::read(&mut pipe, &mut [0u8; 4]).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(3));
        // Without a deadline, the stop flag ends the read.
        pipe.deadline = None;
        let s = Arc::clone(&stop);
        let setter = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            s.store(true, Ordering::SeqCst);
        });
        let err = io::Read::read(&mut pipe, &mut [0u8; 4]).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        setter.join().unwrap();
        // And a wait for a client that never comes ends on stop too.
        let (_n2, _s2, idle) = test_pipe_named("idle");
        assert!(!wait_for_client(&idle, &stop).unwrap());
    }

    fn test_pipe_named(tag: &str) -> (String, PipeSecurity, Handle) {
        let name = format!(r"\\.\pipe\WinBlast0-wintest-{tag}-{}", std::process::id());
        let security = PipeSecurity::for_user(&own_user_sid().unwrap()).unwrap();
        let server = create_instance(&name, true, &security).unwrap();
        (name, security, server)
    }

    #[test]
    fn the_window_reads_the_servers_session_and_owner() {
        let (name, _sec, _server) = test_pipe_named("facts");
        let h = open_client(&name, Duration::from_secs(2)).unwrap();
        let facts = server_facts(&h);
        assert_eq!(facts.pid, std::process::id());
        assert_eq!(facts.session, current_session());
        // The pipe's owner is this process's default owner: the user, or Administrators when
        // the test runs elevated.
        let owner = facts.owner_sid.expect("owner readable with READ_CONTROL");
        assert!(owner == own_user_sid().unwrap() || owner == ADMINISTRATORS_SID, "{owner}");
        assert_eq!(facts.elevated, Some(crate::core::elevation::is_elevated()));
    }
}
