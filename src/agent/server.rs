//! The agent's pipe server: accepts connections, checks who connected, and runs requests through
//! the engine (mutation lock and undo ledger exactly as in the single elevated process).
//!
//! What the agent never does, whoever asks: change an Expert tweak (one that weakens a Windows
//! protection, `TweakDefinition::is_expert`), apply, reset or undo, or a history row of one. The
//! client checks only prove "same user, same session", so any program of the user could ask; the
//! window makes those changes through its own administrator prompt instead. And when the agent
//! runs under another account than the session's user (Administrator Protection), it refuses
//! every tweak that writes the user's settings (`HKCU`): its `HKCU` is not the user's.
//!
//! No connection can hold the agent: the first message must arrive within
//! [`FIRST_MESSAGE_TIMEOUT`] and be at most [`MAX_FIRST_REQUEST`] bytes, every reply must be taken
//! within [`WRITE_TIMEOUT`], and only checked windows keep the agent from ending when idle.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::backend::SystemBackend;
use crate::backup::state_ledger::StateLedger;
use crate::core::i18n::Language;
use crate::core::risk::TweakDefinition;
use crate::executor::engine;

use super::checks::{check_client, same_sid, Expected};
use super::protocol::{
    read_frame, send, ErrorCode, FrameError, Reply, Request, MAX_FIRST_REQUEST, MAX_IDS, MAX_REQUEST, PROTOCOL_VERSION,
};
use super::win::{self, PipeSecurity, ServerPipe};

/// The first message must arrive this soon after connecting, or the connection is closed.
pub const FIRST_MESSAGE_TIMEOUT: Duration = Duration::from_secs(5);
/// A window must take each reply within this time.
pub const WRITE_TIMEOUT: Duration = Duration::from_secs(60);
/// After a last reply (a refusal), the agent waits at most this long for the window to read it.
const LINGER: Duration = Duration::from_secs(2);

/// Everything the server needs. The tests use a `SandboxEnv` backend and a test pipe name.
pub struct ServerConfig {
    pub pipe_name: String,
    pub expected: Expected,
    /// SID of the agent's own token user. When it differs from `expected.user_sid` the agent's
    /// `HKCU` is another account's, and per-user tweaks are refused.
    pub agent_user_sid: String,
    pub backend: Arc<dyn SystemBackend>,
    pub tweaks: Arc<Vec<TweakDefinition>>,
    pub ledger_path: PathBuf,
    /// Stop when no window is connected and no request came for this long. `None` = never.
    pub idle_exit: Option<Duration>,
}

impl ServerConfig {
    /// The agent runs as the session's user (classic UAC), so its `HKCU` is the user's.
    pub fn same_profile(&self) -> bool {
        same_sid(&self.agent_user_sid, &self.expected.user_sid)
    }
}

#[derive(Default)]
struct Shared {
    stop: Arc<AtomicBool>,
    /// Checked windows connected now. Connections that have not passed the checks do not count.
    active: AtomicUsize,
    refused: AtomicUsize,
    last: Mutex<Option<Instant>>,
}

impl Shared {
    fn touch(&self) {
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }

    fn idle_for(&self) -> Duration {
        self.last.lock().unwrap_or_else(|e| e.into_inner()).map_or(Duration::ZERO, |t| t.elapsed())
    }
}

/// A running server.
pub struct ServerHandle {
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ServerHandle {
    /// Connections refused by the client checks so far.
    pub fn refused(&self) -> usize {
        self.shared.refused.load(Ordering::SeqCst)
    }

    /// Checked windows connected now.
    pub fn active(&self) -> usize {
        self.shared.active.load(Ordering::SeqCst)
    }

    /// Stop accepting connections and wait for the accept loop to end.
    pub fn stop(mut self) {
        request_stop(&self.shared);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }

    /// Wait until the server stops by itself (Shutdown request or idle time).
    pub fn wait(mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        if let Some(t) = self.thread.take() {
            request_stop(&self.shared);
            let _ = t.join();
        }
    }
}

/// Set the stop flag. The accept loop and every connection's waits check it a few times a second.
fn request_stop(shared: &Shared) {
    shared.stop.store(true, Ordering::SeqCst);
}

/// Create the first pipe instance (fails if the name is taken) and start serving.
pub fn start(config: ServerConfig) -> std::io::Result<ServerHandle> {
    let security = PipeSecurity::for_user(&config.expected.user_sid)?;
    let first = win::create_instance(&config.pipe_name, true, &security)?;
    let shared = Arc::new(Shared::default());
    shared.touch();
    let config = Arc::new(config);
    if let Some(idle) = config.idle_exit {
        let s = Arc::clone(&shared);
        std::thread::Builder::new().name("agent-idle".into()).spawn(move || {
            while !s.stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(100));
                if s.active.load(Ordering::SeqCst) == 0 && s.idle_for() >= idle {
                    tracing::info!("agent: no window and no request for {}s, stopping", idle.as_secs());
                    request_stop(&s);
                }
            }
        })?;
    }
    let s = Arc::clone(&shared);
    let thread = std::thread::Builder::new()
        .name("agent-accept".into())
        .spawn(move || accept_loop(first, security, config, s))?;
    Ok(ServerHandle { shared, thread: Some(thread) })
}

fn accept_loop(first: win::Handle, security: PipeSecurity, config: Arc<ServerConfig>, shared: Arc<Shared>) {
    // Instances whose connection ended come back here and are listened on again, so at least one
    // instance (and the name) exists for as long as the agent runs.
    let (recycle, returned) = std::sync::mpsc::channel::<win::Handle>();
    let mut next = Some(first);
    while !shared.stop.load(Ordering::SeqCst) {
        let instance = match next.take().or_else(|| returned.try_recv().ok()) {
            Some(h) => h,
            None => match win::create_instance(&config.pipe_name, false, &security) {
                Ok(h) => h,
                Err(e) => {
                    // All instances in use: wait for one to come back.
                    tracing::debug!("agent: new pipe instance: {e}");
                    next = returned.recv_timeout(Duration::from_millis(200)).ok();
                    continue;
                }
            },
        };
        match win::wait_for_client(&instance, &shared.stop) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => {
                // The client went away before it was accepted: listen again on this instance.
                tracing::warn!("agent: connect: {e}");
                win::disconnect(&instance);
                next = Some(instance);
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
        }
        let (c, s) = (Arc::clone(&config), Arc::clone(&shared));
        let pipe = ServerPipe::new(instance, Arc::clone(&shared.stop)).recycled_to(recycle.clone());
        let spawned = std::thread::Builder::new().name("agent-client".into()).spawn(move || serve_connection(pipe, &c, &s));
        if let Err(e) = spawned {
            tracing::warn!("agent: client thread: {e}");
        }
    }
}

fn error(code: ErrorCode, message: impl Into<String>) -> Reply {
    Reply::Error { code, message: message.into() }
}

/// Send a reply within [`WRITE_TIMEOUT`].
fn reply(pipe: &mut ServerPipe, msg: &Reply) -> std::io::Result<()> {
    pipe.deadline = Some(Instant::now() + WRITE_TIMEOUT);
    send(pipe, msg)
}

/// Send a last reply, give the window a moment to read it, then disconnect.
fn reply_and_close(mut pipe: ServerPipe, msg: &Reply) {
    if reply(&mut pipe, msg).is_ok() {
        pipe.linger(LINGER);
    }
}

/// Counts a checked window as connected while it lives.
struct Active<'a>(&'a Shared);

impl<'a> Active<'a> {
    fn new(shared: &'a Shared) -> Self {
        shared.active.fetch_add(1, Ordering::SeqCst);
        shared.touch();
        Self(shared)
    }
}

impl Drop for Active<'_> {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::SeqCst);
        self.0.touch();
    }
}

fn serve_connection(mut pipe: ServerPipe, config: &ServerConfig, shared: &Shared) {
    // The first message is read before the checks: Windows lets the agent read the client's
    // token only after it has read from the pipe. Nothing in it is acted on until the checks pass;
    // it must come soon and be small, so an unchecked connection cannot hold a pipe instance.
    pipe.deadline = Some(Instant::now() + FIRST_MESSAGE_TIMEOUT);
    let first = match read_frame(&mut pipe, MAX_FIRST_REQUEST) {
        Ok(body) => body,
        Err(FrameError::TooLarge(n)) => {
            shared.refused.fetch_add(1, Ordering::SeqCst);
            tracing::warn!("agent: refused a first message of {n} bytes");
            reply_and_close(pipe, &error(ErrorCode::TooLarge, format!("{n} bytes; the limit is {MAX_FIRST_REQUEST}")));
            return;
        }
        Err(FrameError::Io(e)) => {
            tracing::info!("agent: a connection sent no first message: {e}");
            return;
        }
    };
    let facts = win::client_facts(pipe.handle());
    if let Err(why) = check_client(&facts, &config.expected) {
        shared.refused.fetch_add(1, Ordering::SeqCst);
        tracing::warn!("agent: refused process {}: {why}", facts.pid);
        let code = if why == super::checks::Refusal::NotAdministrator { ErrorCode::NotAdministrator } else { ErrorCode::NotAllowed };
        reply_and_close(pipe, &error(code, why.to_string()));
        return;
    }
    let language = match serde_json::from_slice::<Request>(&first) {
        Ok(Request::Hello { protocol, program, language }) => {
            if let Some(refusal) = version_refusal(protocol, &program) {
                tracing::warn!("agent: refused process {}: protocol {protocol}, program {program}", facts.pid);
                reply_and_close(pipe, &refusal);
                return;
            }
            language
        }
        _ => {
            reply_and_close(pipe, &error(ErrorCode::NoHello, "the first message must be Hello"));
            return;
        }
    };
    let _active = Active::new(shared);
    let hello = Reply::Hello {
        protocol: PROTOCOL_VERSION,
        program: env!("CARGO_PKG_VERSION").into(),
        pid: std::process::id(),
        same_profile: config.same_profile(),
    };
    if reply(&mut pipe, &hello).is_err() {
        return;
    }
    tracing::info!("agent: window {} connected", facts.pid);
    loop {
        // A checked window may wait between requests as long as it likes (it keeps the agent);
        // the wait still ends when the agent stops.
        pipe.deadline = None;
        let next = match read_frame(&mut pipe, MAX_REQUEST) {
            Ok(body) => serde_json::from_slice(&body).map_err(|e| error(ErrorCode::BadRequest, e.to_string())),
            Err(FrameError::TooLarge(n)) => {
                tracing::warn!("agent: refused a request of {n} bytes");
                reply_and_close(pipe, &error(ErrorCode::TooLarge, format!("{n} bytes; the limit is {MAX_REQUEST}")));
                return;
            }
            Err(FrameError::Io(_)) => return,
        };
        shared.touch();
        let (answer, stop) = match next {
            Ok(req) => {
                let stop = req == Request::Shutdown;
                (handle_request(&req, config, language), stop)
            }
            Err(refusal) => (refusal, false),
        };
        shared.touch();
        if stop {
            tracing::info!("agent: shutdown requested by window {}", facts.pid);
            request_stop(shared);
            reply_and_close(pipe, &answer);
            return;
        }
        if reply(&mut pipe, &answer).is_err() {
            return;
        }
    }
}

/// `Some(error)` when the window's versions differ from the agent's.
pub fn version_refusal(protocol: u32, program: &str) -> Option<Reply> {
    let ours = env!("CARGO_PKG_VERSION");
    (protocol != PROTOCOL_VERSION || program != ours).then(|| {
        error(
            ErrorCode::VersionMismatch,
            format!("window: protocol {protocol}, program {program}; agent: protocol {PROTOCOL_VERSION}, program {ours}"),
        )
    })
}

/// The ids, deduplicated, when every one is in the catalog; otherwise the error (nothing done).
fn known_ids(ids: &[String], tweaks: &[TweakDefinition]) -> Result<Vec<String>, Reply> {
    if ids.len() > MAX_IDS {
        return Err(error(ErrorCode::BadRequest, format!("{} ids; the limit is {MAX_IDS}", ids.len())));
    }
    let unknown: Vec<String> = ids
        .iter()
        .filter(|id| !tweaks.iter().any(|t| &t.id == *id))
        .take(5)
        .map(|id| id.chars().take(64).collect())
        .collect();
    if !unknown.is_empty() {
        return Err(error(ErrorCode::UnknownTweak, unknown.join(", ")));
    }
    let mut out: Vec<String> = Vec::with_capacity(ids.len());
    for id in ids {
        if !out.contains(id) {
            out.push(id.clone());
        }
    }
    Ok(out)
}

/// At most this many ids are named in a refusal.
const NAMED: usize = 20;

/// Refuse a request that touches an Expert tweak, or, when the agent runs under another account
/// than the user, a tweak that writes the user's settings (per-user or mixed) or a history row
/// that is not a machine-only catalog tweak. Nothing is changed when this refuses.
fn refuse_touchy(ids: &[String], config: &ServerConfig) -> Result<(), Reply> {
    use crate::core::risk::WriteScope;
    let find = |id: &String| config.tweaks.iter().find(|t| &t.id == id);
    let named = |list: Vec<&String>| {
        let mut list: Vec<&str> = list.into_iter().map(String::as_str).collect();
        list.dedup();
        list.into_iter().take(NAMED).collect::<Vec<_>>().join(", ")
    };
    let expert: Vec<&String> = ids.iter().filter(|id| find(id).is_some_and(|t| t.is_expert())).collect();
    if !expert.is_empty() {
        return Err(error(ErrorCode::ExpertTweak, named(expert)));
    }
    if !config.same_profile() {
        let user: Vec<&String> =
            ids.iter().filter(|id| find(id).is_none_or(|t| t.write_scope() != WriteScope::Machine)).collect();
        if !user.is_empty() {
            return Err(error(ErrorCode::OtherProfile, named(user)));
        }
    }
    Ok(())
}

fn open_ledger(config: &ServerConfig) -> Result<StateLedger, Reply> {
    StateLedger::new(&config.ledger_path).map_err(|e| error(ErrorCode::Ledger, e.to_string()))
}

/// Run one request after the handshake. Every mutation holds the global mutation lock for its
/// whole run, so requests from several connections never interleave.
pub fn handle_request(req: &Request, config: &ServerConfig, language: Language) -> Reply {
    let engine_error = |e: crate::core::error::WinBlastError| {
        error(ErrorCode::Engine, crate::core::wintune_i18n::error_text(&e, language))
    };
    let backend = &*config.backend;
    let run = || -> Result<Reply, Reply> {
        let _lock = req.mutates().then(engine::mutation_guard);
        Ok(match req {
            Request::Hello { .. } => error(ErrorCode::BadRequest, "Hello was already sent"),
            Request::Ping => Reply::Pong,
            Request::Shutdown => Reply::Bye,
            Request::Scan => {
                let os = backend.detect_os().map_err(engine_error)?;
                Reply::ScanDone(crate::scanner::run_full_scan_with(backend, &config.tweaks, os.build_number, &os.edition))
            }
            Request::ApplyTweaks { ids } => {
                let ids = known_ids(ids, &config.tweaks)?;
                refuse_touchy(&ids, config)?;
                let ledger = open_ledger(config)?;
                Reply::Batch(engine::apply_batch_with(&ids, &config.tweaks, &ledger, backend))
            }
            Request::UndoTweaks { ids } => {
                let ids = known_ids(ids, &config.tweaks)?;
                refuse_touchy(&ids, config)?;
                let ledger = open_ledger(config)?;
                let (count, unrecorded) = engine::undo_tweaks_by_id_with(&ids, &ledger, backend).map_err(engine_error)?;
                Reply::Undone { count, unrecorded }
            }
            Request::UndoChanges { ledger_ids } => {
                if ledger_ids.len() > MAX_IDS {
                    return Err(error(ErrorCode::BadRequest, format!("{} ids; the limit is {MAX_IDS}", ledger_ids.len())));
                }
                let ledger = open_ledger(config)?;
                let rows: Vec<String> = ledger
                    .get_history()
                    .map_err(engine_error)?
                    .into_iter()
                    .filter(|e| ledger_ids.contains(&e.id))
                    .map(|e| e.tweak_id)
                    .collect();
                refuse_touchy(&rows, config)?;
                let (count, skipped) = engine::undo_changes_by_id_with(ledger_ids, &ledger, backend).map_err(engine_error)?;
                Reply::ChangesUndone { count, skipped }
            }
            Request::ResetToDefault { ids } => {
                let ids = known_ids(ids, &config.tweaks)?;
                refuse_touchy(&ids, config)?;
                let ledger = open_ledger(config)?;
                let count = engine::reset_to_windows_default_with(&ids, &config.tweaks, &ledger, backend).map_err(engine_error)?;
                Reply::Reset { count }
            }
        })
    };
    run().unwrap_or_else(|e| e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::SandboxEnv;

    fn config(sbx: &SandboxEnv) -> ServerConfig {
        ServerConfig {
            pipe_name: String::new(),
            expected: Expected { exe: String::new(), session: 0, user_sid: "S-1-5-21-1-2-3-1001".into() },
            agent_user_sid: "S-1-5-21-1-2-3-1001".into(),
            backend: Arc::new(sbx.clone()),
            tweaks: Arc::new(crate::core::risk::load_embedded_rules()),
            ledger_path: sbx.default_ledger_path(),
            idle_exit: None,
        }
    }

    #[test]
    fn unknown_tweaks_are_refused_and_nothing_is_changed() {
        let sbx = SandboxEnv::new();
        let cfg = config(&sbx);
        let before = sbx.registry_snapshot();
        let reply = handle_request(
            &Request::ApplyTweaks { ids: vec!["menu_show_delay".into(), r"HKLM\SOFTWARE\x".into()] },
            &cfg,
            Language::English,
        );
        assert!(matches!(reply, Reply::Error { code: ErrorCode::UnknownTweak, ref message } if message.contains("HKLM")));
        assert_eq!(sbx.registry_snapshot(), before, "a refused batch writes nothing, not even the known tweak");
        for req in [
            Request::UndoTweaks { ids: vec!["nope".into()] },
            Request::ResetToDefault { ids: vec!["nope".into()] },
        ] {
            assert!(matches!(handle_request(&req, &cfg, Language::English), Reply::Error { code: ErrorCode::UnknownTweak, .. }));
        }
        let too_many = Request::UndoChanges { ledger_ids: vec![1; MAX_IDS + 1] };
        assert!(matches!(handle_request(&too_many, &cfg, Language::English), Reply::Error { code: ErrorCode::BadRequest, .. }));
    }

    #[test]
    fn versions_must_match_exactly() {
        assert!(version_refusal(PROTOCOL_VERSION, env!("CARGO_PKG_VERSION")).is_none());
        assert!(matches!(version_refusal(PROTOCOL_VERSION + 1, env!("CARGO_PKG_VERSION")), Some(Reply::Error { code: ErrorCode::VersionMismatch, .. })));
        assert!(matches!(version_refusal(PROTOCOL_VERSION, "0.0.1"), Some(Reply::Error { code: ErrorCode::VersionMismatch, .. })));
    }

    #[test]
    fn duplicate_ids_run_once() {
        let tweaks = crate::core::risk::load_embedded_rules();
        let ids = vec!["menu_show_delay".to_string(), "menu_show_delay".to_string()];
        assert_eq!(known_ids(&ids, &tweaks).unwrap(), vec!["menu_show_delay".to_string()]);
    }

    /// An Expert tweak with plain `HKLM` registry actions (sandbox-friendly).
    fn expert_id() -> String {
        let id = "disable_spectre_meltdown_mitigations";
        assert!(crate::core::risk::load_embedded_rules().iter().any(|t| t.id == id && t.is_expert()));
        id.to_string()
    }

    #[test]
    fn expert_tweaks_are_never_changed_by_the_agent() {
        let sbx = SandboxEnv::new();
        let cfg = config(&sbx);
        let before = sbx.registry_snapshot();
        let expert = expert_id();
        for req in [
            Request::ApplyTweaks { ids: vec!["menu_show_delay".into(), expert.clone()] },
            Request::ResetToDefault { ids: vec![expert.clone()] },
            Request::UndoTweaks { ids: vec![expert.clone()] },
        ] {
            let got = handle_request(&req, &cfg, Language::English);
            assert!(matches!(got, Reply::Error { code: ErrorCode::ExpertTweak, ref message } if message.contains(&expert)), "{req:?}: {got:?}");
        }
        assert_eq!(sbx.registry_snapshot(), before, "a refused batch writes nothing, not even the other tweak");

        // A history row of an Expert tweak (made by the elevated window) is refused too.
        let ledger = StateLedger::new(&cfg.ledger_path).unwrap();
        let tweaks = crate::core::risk::load_embedded_rules();
        let report = engine::apply_batch_with(std::slice::from_ref(&expert), &tweaks, &ledger, &sbx);
        assert!(report.failed().is_empty(), "{report:?}");
        let rows: Vec<i64> = ledger.get_history().unwrap().into_iter().filter(|e| e.tweak_id == expert).map(|e| e.id).collect();
        assert!(!rows.is_empty());
        let after_apply = sbx.registry_snapshot();
        let got = handle_request(&Request::UndoChanges { ledger_ids: rows }, &cfg, Language::English);
        assert!(matches!(got, Reply::Error { code: ErrorCode::ExpertTweak, .. }), "{got:?}");
        assert_eq!(sbx.registry_snapshot(), after_apply);
    }

    #[test]
    fn under_another_account_only_machine_tweaks_are_served() {
        use crate::core::risk::WriteScope;
        let sbx = SandboxEnv::new();
        let cfg = ServerConfig { agent_user_sid: "S-1-5-21-9-9-9-1002".into(), ..config(&sbx) };
        assert!(!cfg.same_profile() && config(&sbx).same_profile());
        let tweaks = crate::core::risk::load_embedded_rules();
        let pick = |s: WriteScope| tweaks.iter().find(|t| t.write_scope() == s && !t.is_expert()).unwrap().id.clone();
        let before = sbx.registry_snapshot();
        for id in [pick(WriteScope::PerUser), pick(WriteScope::Mixed)] {
            for req in [
                Request::ApplyTweaks { ids: vec![id.clone()] },
                Request::ResetToDefault { ids: vec![id.clone()] },
                Request::UndoTweaks { ids: vec![id.clone()] },
            ] {
                let got = handle_request(&req, &cfg, Language::English);
                assert!(matches!(got, Reply::Error { code: ErrorCode::OtherProfile, .. }), "{req:?}: {got:?}");
            }
        }
        assert_eq!(sbx.registry_snapshot(), before);
        // A machine-only tweak is served.
        let machine = pick(WriteScope::Machine);
        let got = handle_request(&Request::ApplyTweaks { ids: vec![machine.clone()] }, &cfg, Language::English);
        assert!(matches!(got, Reply::Batch(_)), "{got:?}");
        let got = handle_request(&Request::UndoTweaks { ids: vec![machine] }, &cfg, Language::English);
        assert!(matches!(got, Reply::Undone { .. }), "{got:?}");
    }
}
