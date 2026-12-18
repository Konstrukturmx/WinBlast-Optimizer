//! The window's side: connect to the agent, check that the other end really is the agent (same
//! session, administrator-owned or elevated), say hello, and send requests with timeouts. Starts
//! the agent through UAC when none is running, and only from the installed copy under Program
//! Files: a copy in a folder the user can write to could be swapped before the prompt.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::core::i18n::Language;
use crate::executor::engine::BatchReport;
use crate::scanner::ScanResult;

use super::checks::{check_server, same_exe, ServerFacts};
use super::protocol::{read_frame, send, ErrorCode, FrameError, Reply, Request, MAX_REPLY, PROTOCOL_VERSION};
use super::win::{self, ClientPipe};

/// Short requests (hello, ping).
pub const SHORT: Duration = Duration::from_secs(10);
/// Scans and changes: some tweaks run PowerShell or DISM and take minutes.
pub const LONG: Duration = Duration::from_secs(15 * 60);

/// Why a request through the agent did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentError {
    /// No agent is listening on the pipe.
    NotRunning,
    /// The UAC prompt to start the agent was cancelled. A normal outcome.
    UacCancelled,
    /// The agent could not be started, or did not open its pipe in time.
    StartFailed(String),
    /// The pipe's server is not this program: someone else holds the name. Nothing was sent
    /// after the check.
    NotTheAgent(String),
    /// The agent answered with an error.
    Refused(ErrorCode, String),
    /// The connection failed or timed out.
    Io(String),
    /// The agent answered with a reply that does not fit the request.
    Unexpected,
    /// The window is not the installed copy under Program Files (the path is named when known).
    /// The agent is started only from there, and serves only that exe.
    NotInstalled(String),
}

impl std::fmt::Display for AgentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AgentError::NotRunning => write!(f, "the agent is not running"),
            AgentError::UacCancelled => write!(f, "the administrator prompt was cancelled"),
            AgentError::StartFailed(e) => write!(f, "the agent could not be started: {e}"),
            AgentError::NotTheAgent(p) => write!(f, "the pipe belongs to another program ({p})"),
            AgentError::Refused(code, m) => write!(f, "{code:?}: {m}"),
            AgentError::Io(e) => write!(f, "{e}"),
            AgentError::Unexpected => write!(f, "the agent sent an unexpected reply"),
            AgentError::NotInstalled(p) => write!(f, "the window is not the installed copy ({p})"),
        }
    }
}

/// One connection to the agent, past the handshake.
pub struct AgentClient {
    pipe: ClientPipe,
    /// Process id of the agent.
    pub agent_pid: u32,
    /// The agent runs as the session's user (its `HKCU` is the user's). See `route.rs`.
    pub same_profile: bool,
}

impl AgentClient {
    /// Connect to the agent on `pipe_name` and say hello. Before anything is sent the server must
    /// be in this session and hold administrator rights (`checks::check_server`); otherwise
    /// someone else took the name: `NotTheAgent`, and the caller must not prompt for UAC again.
    pub fn connect(pipe_name: &str, language: Language) -> Result<Self, AgentError> {
        Self::connect_checked(pipe_name, language, true)
    }

    /// Tests only: the test server runs in the test process without administrator rights, so the
    /// "administrator-owned or elevated" part of the server check is left out (session and exe
    /// are still checked). The window never calls this.
    #[doc(hidden)]
    pub fn connect_to_test_server(pipe_name: &str, language: Language) -> Result<Self, AgentError> {
        Self::connect_checked(pipe_name, language, false)
    }

    fn connect_checked(pipe_name: &str, language: Language, need_admin_server: bool) -> Result<Self, AgentError> {
        let handle = win::open_client(pipe_name, SHORT).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => AgentError::NotRunning,
            _ => AgentError::Io(e.to_string()),
        })?;
        // A pipe of the same name opened by another program (name squatting) is not the agent.
        let facts = win::server_facts(&handle);
        let facts = if need_admin_server { facts } else { ServerFacts { elevated: Some(true), ..facts } };
        let session = win::current_session().ok_or_else(|| AgentError::NotTheAgent("session unknown".into()))?;
        let own = win::own_exe().unwrap_or_default();
        if let Err(why) = check_server(&facts, session, &own) {
            tracing::warn!("agent pipe {pipe_name}: {why}");
            return Err(AgentError::NotTheAgent(why.to_string()));
        }
        let mut client =
            Self { pipe: ClientPipe { handle, deadline: Instant::now() + SHORT }, agent_pid: facts.pid, same_profile: false };
        let hello = Request::Hello { protocol: PROTOCOL_VERSION, program: env!("CARGO_PKG_VERSION").into(), language };
        match client.request(&hello, SHORT)? {
            Reply::Hello { protocol, program, same_profile, .. }
                if protocol == PROTOCOL_VERSION && program == env!("CARGO_PKG_VERSION") =>
            {
                client.same_profile = same_profile;
                Ok(client)
            }
            Reply::Hello { protocol, program, .. } => Err(AgentError::Refused(
                ErrorCode::VersionMismatch,
                format!("agent: protocol {protocol}, program {program}"),
            )),
            _ => Err(AgentError::Unexpected),
        }
    }

    /// Send one request and read its reply. An `Error` reply comes back as `Refused`.
    pub fn request(&mut self, req: &Request, timeout: Duration) -> Result<Reply, AgentError> {
        self.pipe.deadline = Instant::now() + timeout;
        send(&mut self.pipe, req).map_err(|e| AgentError::Io(e.to_string()))?;
        let body = read_frame(&mut self.pipe, MAX_REPLY).map_err(|e| match e {
            FrameError::TooLarge(n) => AgentError::Io(format!("reply of {n} bytes is over the limit")),
            FrameError::Io(e) => AgentError::Io(e.to_string()),
        })?;
        match serde_json::from_slice::<Reply>(&body).map_err(|e| AgentError::Io(e.to_string()))? {
            Reply::Error { code, message } => Err(AgentError::Refused(code, message)),
            reply => Ok(reply),
        }
    }

    pub fn ping(&mut self) -> Result<(), AgentError> {
        match self.request(&Request::Ping, SHORT)? {
            Reply::Pong => Ok(()),
            _ => Err(AgentError::Unexpected),
        }
    }

    pub fn scan(&mut self) -> Result<Vec<ScanResult>, AgentError> {
        match self.request(&Request::Scan, LONG)? {
            Reply::ScanDone(r) => Ok(r),
            _ => Err(AgentError::Unexpected),
        }
    }

    pub fn apply(&mut self, ids: &[String]) -> Result<BatchReport, AgentError> {
        match self.request(&Request::ApplyTweaks { ids: ids.to_vec() }, LONG)? {
            Reply::Batch(r) => Ok(r),
            _ => Err(AgentError::Unexpected),
        }
    }

    /// "Off": rows undone, and the tweaks without a recorded earlier value.
    pub fn undo_tweaks(&mut self, ids: &[String]) -> Result<(usize, Vec<String>), AgentError> {
        match self.request(&Request::UndoTweaks { ids: ids.to_vec() }, LONG)? {
            Reply::Undone { count, unrecorded } => Ok((count, unrecorded)),
            _ => Err(AgentError::Unexpected),
        }
    }

    pub fn undo_changes(&mut self, ledger_ids: &[i64]) -> Result<(usize, Vec<i64>), AgentError> {
        match self.request(&Request::UndoChanges { ledger_ids: ledger_ids.to_vec() }, LONG)? {
            Reply::ChangesUndone { count, skipped } => Ok((count, skipped)),
            _ => Err(AgentError::Unexpected),
        }
    }

    pub fn reset_to_default(&mut self, ids: &[String]) -> Result<usize, AgentError> {
        match self.request(&Request::ResetToDefault { ids: ids.to_vec() }, LONG)? {
            Reply::Reset { count } => Ok(count),
            _ => Err(AgentError::Unexpected),
        }
    }

    pub fn shutdown(mut self) -> Result<(), AgentError> {
        match self.request(&Request::Shutdown, SHORT)? {
            Reply::Bye => Ok(()),
            _ => Err(AgentError::Unexpected),
        }
    }
}

/// The exe the agent is started from: the installed copy, and only when this window is that copy
/// (the agent serves only its own exe) and only administrators can change it. `installed` and
/// `protected` are passed in so tests can use their own paths.
pub fn agent_exe(own: &str, installed: Option<&Path>, protected: impl Fn(&Path) -> bool) -> Result<PathBuf, AgentError> {
    let Some(installed) = installed else { return Err(AgentError::NotInstalled(String::new())) };
    let named = || AgentError::NotInstalled(installed.display().to_string());
    if !installed.is_file() || !same_exe(own, &installed.to_string_lossy()) || !protected(installed) {
        return Err(named());
    }
    Ok(installed.to_path_buf())
}

/// [`agent_exe`] for this window and the real Program Files copy.
pub fn installed_agent_exe() -> Result<PathBuf, AgentError> {
    let own = win::own_exe().map(|p| crate::core::updater::clean_exe_path(&p)).unwrap_or_default();
    let installed = crate::core::install::installed_exe();
    agent_exe(&own, installed.as_deref(), crate::core::trust::is_protected_program)
}

/// Start `<exe> agent` with administrator rights (UAC prompt). Returns once Windows has started
/// it; the agent then opens its pipe. `exe` comes from [`installed_agent_exe`].
pub fn start_elevated(exe: &Path) -> Result<(), AgentError> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let exe = exe.to_string_lossy();
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let (verb, file, args) = (wide("runas"), wide(&exe), wide(super::AGENT_ARG));
    // SAFETY: zeroed SHELLEXECUTEINFOW is its documented initial state; every string outlives
    // the call; the returned process handle is closed by `Handle`.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::MaybeUninit::zeroed().assume_init() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.lpVerb = PCWSTR(verb.as_ptr());
    info.lpFile = PCWSTR(file.as_ptr());
    info.lpParameters = PCWSTR(args.as_ptr());
    info.nShow = SW_HIDE.0;
    // SAFETY: `info` is fully initialised above.
    match unsafe { ShellExecuteExW(&mut info) } {
        Ok(()) => {
            drop(win::Handle(info.hProcess));
            Ok(())
        }
        // ERROR_CANCELLED: the user said no to the UAC prompt.
        Err(e) if e.code() == windows::Win32::Foundation::ERROR_CANCELLED.to_hresult() => Err(AgentError::UacCancelled),
        Err(e) => Err(AgentError::StartFailed(e.to_string())),
    }
}

/// Connect to this session's agent, starting it through UAC when none is running. Only the
/// installed copy uses the agent (`NotInstalled` otherwise, before any prompt). A pipe held by
/// another program (`NotTheAgent`) is reported as it is, without a new prompt.
pub fn connect_or_start(language: Language) -> Result<AgentClient, AgentError> {
    let exe = installed_agent_exe()?;
    let name = super::pipe_name().ok_or_else(|| AgentError::StartFailed("session unknown".into()))?;
    match AgentClient::connect(&name, language) {
        Err(AgentError::NotRunning) => {}
        other => return other,
    }
    start_elevated(&exe)?;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match AgentClient::connect(&name, language) {
            Err(AgentError::NotRunning) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(200)),
            Err(AgentError::NotRunning) => return Err(AgentError::StartFailed("the agent did not open its pipe".into())),
            other => return other,
        }
    }
}

static SHARED: std::sync::Mutex<Option<AgentClient>> = std::sync::Mutex::new(None);

/// Run `f` on the window's one connection to the agent, connecting (and starting the agent) when
/// needed. The connection stays open while the window runs, so the agent stays too; it ends a
/// minute after the window closes. A failed connection is dropped and made anew next time.
pub fn with_agent<T>(language: Language, f: impl FnOnce(&mut AgentClient) -> Result<T, AgentError>) -> Result<T, AgentError> {
    let mut slot = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(c) = slot.as_mut() {
        if c.ping().is_err() {
            *slot = None;
        }
    }
    if slot.is_none() {
        *slot = Some(connect_or_start(language)?);
    }
    let Some(client) = slot.as_mut() else { return Err(AgentError::NotRunning) };
    let res = f(client);
    if matches!(res, Err(AgentError::Io(_)) | Err(AgentError::Unexpected)) {
        *slot = None;
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_starts_only_from_the_protected_installed_copy() {
        let dir = std::env::temp_dir().join(format!("wb-agent-exe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let installed = dir.join("winblast0.exe");
        std::fs::write(&installed, b"x").unwrap();
        let own = installed.to_string_lossy().into_owned();
        let yes = |_: &Path| true;
        assert_eq!(agent_exe(&own, Some(&installed), yes), Ok(installed.clone()));
        // Not installed at all, or the file is missing.
        assert_eq!(agent_exe(&own, None, yes), Err(AgentError::NotInstalled(String::new())));
        let missing = dir.join("missing.exe");
        assert!(matches!(agent_exe(&missing.to_string_lossy(), Some(&missing), yes), Err(AgentError::NotInstalled(_))));
        // The window runs from another folder (a download): its own path is never started.
        let portable = r"C:\Users\x\Downloads\winblast0.exe";
        assert!(matches!(agent_exe(portable, Some(&installed), yes), Err(AgentError::NotInstalled(p)) if !p.is_empty()));
        // A copy that others could change is not used.
        assert!(matches!(agent_exe(&own, Some(&installed), |_: &Path| false), Err(AgentError::NotInstalled(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
