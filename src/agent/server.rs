//! The agent's pipe server: accepts connections, checks who connected, and runs requests through
//! the engine (mutation lock and undo ledger exactly as in the single elevated process).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::backend::SystemBackend;
use crate::backup::state_ledger::StateLedger;
use crate::core::i18n::Language;
use crate::core::risk::TweakDefinition;
use crate::executor::engine;

use super::checks::{check_client, Expected};
use super::protocol::{read_frame, send, ErrorCode, FrameError, Reply, Request, MAX_IDS, MAX_REQUEST, PROTOCOL_VERSION};
use super::win::{self, PipeSecurity, ServerPipe};

/// Everything the server needs. The tests use a `SandboxEnv` backend and a test pipe name.
pub struct ServerConfig {
    pub pipe_name: String,
    pub expected: Expected,
    pub backend: Arc<dyn SystemBackend>,
    pub tweaks: Arc<Vec<TweakDefinition>>,
    pub ledger_path: PathBuf,
    /// Stop when no window is connected and no request came for this long. `None` = never.
    pub idle_exit: Option<Duration>,
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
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
    pipe_name: String,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ServerHandle {
    /// Connections refused by the client checks so far.
    pub fn refused(&self) -> usize {
        self.shared.refused.load(Ordering::SeqCst)
    }

    /// Stop accepting connections and wait for the accept loop to end.
    pub fn stop(mut self) {
        request_stop(&self.shared, &self.pipe_name);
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
            request_stop(&self.shared, &self.pipe_name);
            let _ = t.join();
        }
    }
}

/// Set the stop flag and wake the accept loop, which waits in `ConnectNamedPipe`, by connecting
/// to it once.
fn request_stop(shared: &Shared, pipe_name: &str) {
    if !shared.stop.swap(true, Ordering::SeqCst) {
        let _ = win::open_client(pipe_name, Duration::from_secs(2));
    }
}

/// Create the first pipe instance (fails if the name is taken) and start serving.
pub fn start(config: ServerConfig) -> std::io::Result<ServerHandle> {
    let security = PipeSecurity::for_user(&config.expected.user_sid)?;
    let first = win::create_instance(&config.pipe_name, true, &security)?;
    let shared = Arc::new(Shared::default());
    shared.touch();
    let pipe_name = config.pipe_name.clone();
    let config = Arc::new(config);
    if let Some(idle) = config.idle_exit {
        let (s, name) = (Arc::clone(&shared), pipe_name.clone());
        std::thread::Builder::new().name("agent-idle".into()).spawn(move || {
            while !s.stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(250));
                if s.active.load(Ordering::SeqCst) == 0 && s.idle_for() >= idle {
                    tracing::info!("agent: no window and no request for {}s, stopping", idle.as_secs());
                    request_stop(&s, &name);
                }
            }
        })?;
    }
    let s = Arc::clone(&shared);
    let thread = std::thread::Builder::new()
        .name("agent-accept".into())
        .spawn(move || accept_loop(first, security, config, s))?;
    Ok(ServerHandle { shared, pipe_name, thread: Some(thread) })
}

fn accept_loop(first: win::Handle, security: PipeSecurity, config: Arc<ServerConfig>, shared: Arc<Shared>) {
    let mut next = Some(first);
    while !shared.stop.load(Ordering::SeqCst) {
        let instance = match next.take() {
            Some(h) => h,
            None => match win::create_instance(&config.pipe_name, false, &security) {
                Ok(h) => h,
                Err(e) => {
                    // All instances in use: wait for one to end.
                    tracing::warn!("agent: new pipe instance: {e}");
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                }
            },
        };
        if let Err(e) = win::wait_for_client(&instance) {
            tracing::warn!("agent: connect: {e}");
            continue;
        }
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        shared.active.fetch_add(1, Ordering::SeqCst);
        shared.touch();
        let (c, s) = (Arc::clone(&config), Arc::clone(&shared));
        let spawned = std::thread::Builder::new().name("agent-client".into()).spawn(move || {
            serve_connection(ServerPipe(instance), &c, &s);
            s.active.fetch_sub(1, Ordering::SeqCst);
            s.touch();
        });
        if let Err(e) = spawned {
            tracing::warn!("agent: client thread: {e}");
            shared.active.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

fn error(code: ErrorCode, message: impl Into<String>) -> Reply {
    Reply::Error { code, message: message.into() }
}

/// Read one request; a too-large one is answered and ends the connection.
fn next_request(pipe: &mut ServerPipe) -> Option<Result<Request, Reply>> {
    match read_frame(pipe, MAX_REQUEST) {
        Ok(body) => Some(serde_json::from_slice(&body).map_err(|e| error(ErrorCode::BadRequest, e.to_string()))),
        Err(FrameError::TooLarge(n)) => {
            tracing::warn!("agent: refused a request of {n} bytes");
            let _ = send(pipe, &error(ErrorCode::TooLarge, format!("{n} bytes; the limit is {MAX_REQUEST}")));
            None
        }
        Err(FrameError::Io(_)) => None,
    }
}

fn serve_connection(mut pipe: ServerPipe, config: &ServerConfig, shared: &Shared) {
    // The first message is read before the checks: Windows lets the agent read the client's
    // token only after it has read from the pipe. Nothing in it is acted on until the checks pass.
    let first = match read_frame(&mut pipe, MAX_REQUEST) {
        Ok(body) => body,
        Err(FrameError::TooLarge(n)) => {
            shared.refused.fetch_add(1, Ordering::SeqCst);
            tracing::warn!("agent: refused a first message of {n} bytes");
            let _ = send(&mut pipe, &error(ErrorCode::TooLarge, format!("{n} bytes; the limit is {MAX_REQUEST}")));
            return;
        }
        Err(FrameError::Io(_)) => return,
    };
    let facts = win::client_facts(&pipe.0);
    if let Err(why) = check_client(&facts, &config.expected) {
        shared.refused.fetch_add(1, Ordering::SeqCst);
        tracing::warn!("agent: refused process {}: {why}", facts.pid);
        let _ = send(&mut pipe, &error(ErrorCode::NotAllowed, why.to_string()));
        return;
    }
    let language = match serde_json::from_slice::<Request>(&first) {
        Ok(Request::Hello { protocol, program, language }) => {
            if let Some(reply) = version_refusal(protocol, &program) {
                tracing::warn!("agent: refused process {}: protocol {protocol}, program {program}", facts.pid);
                let _ = send(&mut pipe, &reply);
                return;
            }
            language
        }
        _ => {
            let _ = send(&mut pipe, &error(ErrorCode::NoHello, "the first message must be Hello"));
            return;
        }
    };
    let hello = Reply::Hello { protocol: PROTOCOL_VERSION, program: env!("CARGO_PKG_VERSION").into(), pid: std::process::id() };
    if send(&mut pipe, &hello).is_err() {
        return;
    }
    tracing::info!("agent: window {} connected", facts.pid);
    while let Some(next) = next_request(&mut pipe) {
        shared.touch();
        let (reply, stop) = match next {
            Ok(req) => {
                let stop = req == Request::Shutdown;
                (handle_request(&req, config, language), stop)
            }
            Err(reply) => (reply, false),
        };
        shared.touch();
        if send(&mut pipe, &reply).is_err() {
            return;
        }
        if stop {
            tracing::info!("agent: shutdown requested by window {}", facts.pid);
            request_stop(shared, &config.pipe_name);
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
                let ledger = open_ledger(config)?;
                Reply::Batch(engine::apply_batch_with(&ids, &config.tweaks, &ledger, backend))
            }
            Request::UndoTweaks { ids } => {
                let ids = known_ids(ids, &config.tweaks)?;
                let ledger = open_ledger(config)?;
                let (count, unrecorded) = engine::undo_tweaks_by_id_with(&ids, &ledger, backend).map_err(engine_error)?;
                Reply::Undone { count, unrecorded }
            }
            Request::UndoChanges { ledger_ids } => {
                if ledger_ids.len() > MAX_IDS {
                    return Err(error(ErrorCode::BadRequest, format!("{} ids; the limit is {MAX_IDS}", ledger_ids.len())));
                }
                let ledger = open_ledger(config)?;
                let (count, skipped) = engine::undo_changes_by_id_with(ledger_ids, &ledger, backend).map_err(engine_error)?;
                Reply::ChangesUndone { count, skipped }
            }
            Request::ResetToDefault { ids } => {
                let ids = known_ids(ids, &config.tweaks)?;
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
            expected: Expected { exe: String::new(), session: 0, user_sid: String::new() },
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
}
