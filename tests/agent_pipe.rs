//! The agent's named pipe end to end, in one process: the server runs on a test pipe name with a
//! `SandboxEnv` backend, the client talks to it like the window would. Creating a named pipe does
//! not change the system, so these run on the developer machine. The real elevated agent is
//! tested in the VM (`tests/vm_agent.rs`).

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use winblast0::agent::checks::Expected;
use winblast0::agent::client::{AgentClient, AgentError};
use winblast0::agent::protocol::{self, ErrorCode, Reply, Request, MAX_REQUEST, PROTOCOL_VERSION};
use winblast0::agent::server::{self, ServerConfig, ServerHandle};
use winblast0::agent::win;
use winblast0::backend::{SandboxEnv, SystemBackend};
use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::i18n::Language;
use winblast0::executor::engine::TweakOutcome;
use winblast0::scanner::TweakState;

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn unique_name() -> String {
    format!(r"\\.\pipe\WinBlast0-agent-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst))
}

/// What the agent expects of a client: this test program, this session, this user.
fn me() -> Expected {
    Expected {
        exe: win::own_exe().unwrap(),
        session: win::current_session().unwrap(),
        user_sid: win::own_user_sid().unwrap(),
    }
}

fn config(sbx: &SandboxEnv, expected: Expected, idle: Option<Duration>) -> ServerConfig {
    ServerConfig {
        pipe_name: unique_name(),
        agent_user_sid: expected.user_sid.clone(),
        expected,
        backend: Arc::new(sbx.clone()),
        tweaks: Arc::new(winblast0::core::risk::load_embedded_rules()),
        ledger_path: sbx.default_ledger_path(),
        idle_exit: idle,
    }
}

fn start_config(config: ServerConfig) -> (String, ServerHandle) {
    let name = config.pipe_name.clone();
    (name, server::start(config).unwrap())
}

fn start_with(sbx: &SandboxEnv, expected: Expected, idle: Option<Duration>) -> (String, ServerHandle) {
    start_config(config(sbx, expected, idle))
}

fn start(sbx: &SandboxEnv) -> (String, ServerHandle) {
    start_with(sbx, me(), None)
}

/// The test server runs in this process without administrator rights, so the window's check
/// that the server is administrator-owned is left out here (tested on its own below).
fn connect(name: &str) -> AgentClient {
    AgentClient::connect_to_test_server(name, Language::English).unwrap()
}

/// A raw connection: send `frames` as they are and read one reply.
fn raw_exchange(name: &str, frames: &[Vec<u8>]) -> Reply {
    let handle = win::open_client(name, Duration::from_secs(5)).unwrap();
    let mut pipe = win::ClientPipe { handle, deadline: Instant::now() + Duration::from_secs(10) };
    for f in frames {
        pipe.write_all(f).unwrap();
    }
    let body = protocol::read_frame(&mut pipe, protocol::MAX_REPLY).unwrap();
    serde_json::from_slice(&body).unwrap()
}

fn framed(req: &Request) -> Vec<u8> {
    let mut v = Vec::new();
    protocol::send(&mut v, req).unwrap();
    v
}

fn hello(protocol: u32, program: &str) -> Vec<u8> {
    framed(&Request::Hello { protocol, program: program.into(), language: Language::English })
}

const OURS: &str = env!("CARGO_PKG_VERSION");

#[test]
fn handshake_then_ping() {
    let sbx = SandboxEnv::new();
    let (name, _server) = start(&sbx);
    let mut c = connect(&name);
    assert_eq!(c.agent_pid, std::process::id());
    c.ping().unwrap();
    c.ping().unwrap();
}

#[test]
fn version_mismatch_and_missing_hello_are_refused() {
    let sbx = SandboxEnv::new();
    let (name, _server) = start(&sbx);
    for frames in [vec![hello(PROTOCOL_VERSION + 1, OURS)], vec![hello(PROTOCOL_VERSION, "0.0.0")]] {
        assert!(matches!(raw_exchange(&name, &frames), Reply::Error { code: ErrorCode::VersionMismatch, .. }));
    }
    assert!(matches!(raw_exchange(&name, &[framed(&Request::Ping)]), Reply::Error { code: ErrorCode::NoHello, .. }));
    // A second Hello on a connection is a bad request.
    let mut c = connect(&name);
    let again = Request::Hello { protocol: PROTOCOL_VERSION, program: OURS.into(), language: Language::English };
    assert!(matches!(c.request(&again, Duration::from_secs(5)), Err(AgentError::Refused(ErrorCode::BadRequest, _))));
}

#[test]
fn oversized_messages_are_refused() {
    let sbx = SandboxEnv::new();
    let (name, _server) = start(&sbx);
    let over = ((MAX_REQUEST + 1) as u32).to_le_bytes().to_vec();
    // As the first message...
    assert!(matches!(raw_exchange(&name, std::slice::from_ref(&over)), Reply::Error { code: ErrorCode::TooLarge, .. }));
    // ...and after the handshake (the hello reply comes first, then the refusal).
    let handle = win::open_client(&name, Duration::from_secs(5)).unwrap();
    let mut pipe = win::ClientPipe { handle, deadline: Instant::now() + Duration::from_secs(10) };
    pipe.write_all(&hello(PROTOCOL_VERSION, OURS)).unwrap();
    let first: Reply = serde_json::from_slice(&protocol::read_frame(&mut pipe, 1 << 20).unwrap()).unwrap();
    assert!(matches!(first, Reply::Hello { .. }));
    pipe.write_all(&over).unwrap();
    let second: Reply = serde_json::from_slice(&protocol::read_frame(&mut pipe, 1 << 20).unwrap()).unwrap();
    assert!(matches!(second, Reply::Error { code: ErrorCode::TooLarge, .. }));
    // The agent closed that connection.
    assert!(protocol::read_frame(&mut pipe, 1 << 20).is_err());
    // Garbage that is not a request is refused without ending the agent.
    let mut c = connect(&name);
    let mut junk = Vec::new();
    protocol::write_frame(&mut junk, b"{\"ApplyTweaks\":{\"paths\":[\"HKLM\"]}}").unwrap();
    assert!(matches!(raw_exchange(&name, &[hello(PROTOCOL_VERSION, OURS), junk]), Reply::Hello { .. }));
    c.ping().unwrap();
}

#[test]
fn unknown_tweak_ids_are_refused_and_nothing_changes() {
    let sbx = SandboxEnv::new();
    let (name, _server) = start(&sbx);
    let before = sbx.registry_snapshot();
    let mut c = connect(&name);
    let got = c.apply(&["menu_show_delay".into(), r"HKLM\SYSTEM\CurrentControlSet".into()]);
    assert!(matches!(got, Err(AgentError::Refused(ErrorCode::UnknownTweak, ref m)) if m.contains("HKLM")), "{got:?}");
    assert!(matches!(c.undo_tweaks(&["no_such_tweak".into()]), Err(AgentError::Refused(ErrorCode::UnknownTweak, _))));
    assert!(matches!(c.reset_to_default(&["no_such_tweak".into()]), Err(AgentError::Refused(ErrorCode::UnknownTweak, _))));
    assert_eq!(sbx.registry_snapshot(), before);
    assert!(StateLedger::new(&sbx.default_ledger_path()).unwrap().get_history().unwrap().is_empty());
}

fn state_of(c: &mut AgentClient, id: &str) -> TweakState {
    c.scan().unwrap().into_iter().find(|r| r.tweak_id == id).unwrap().current_state
}

#[test]
fn apply_read_back_and_undo_byte_for_byte_through_the_pipe() {
    let sbx = SandboxEnv::new();
    let (name, _server) = start(&sbx);
    let before = sbx.registry_snapshot();
    let mut c = connect(&name);
    let ids = vec!["menu_show_delay".to_string()];
    assert_ne!(state_of(&mut c, "menu_show_delay"), TweakState::AlreadyOptimized);

    // Apply, read back through the agent's own scan.
    let report = c.apply(&ids).unwrap();
    assert!(matches!(report.results[..], [(ref id, TweakOutcome::Applied { verified: true, .. })] if id == "menu_show_delay"), "{report:?}");
    assert_eq!(state_of(&mut c, "menu_show_delay"), TweakState::AlreadyOptimized);
    assert_ne!(sbx.registry_snapshot(), before);

    // Off: the recorded values come back exactly.
    let (count, unrecorded) = c.undo_tweaks(&ids).unwrap();
    assert!(count >= 1 && unrecorded.is_empty());
    assert_eq!(sbx.registry_snapshot(), before, "undo through the pipe must restore every byte");

    // The same through history rows ("undo change 42").
    c.apply(&ids).unwrap();
    let ledger = StateLedger::new(&sbx.default_ledger_path()).unwrap();
    let open: Vec<i64> = ledger.get_history().unwrap().into_iter().filter(|e| !e.rolled_back).map(|e| e.id).collect();
    assert!(!open.is_empty());
    let (count, skipped) = c.undo_changes(&open).unwrap();
    assert_eq!((count, skipped), (open.len(), vec![]));
    assert_eq!(sbx.registry_snapshot(), before);
    // Rows that are already undone, or do not exist, are named and left alone.
    let (count, skipped) = c.undo_changes(&[open[0], 999_999]).unwrap();
    assert_eq!((count, skipped), (0, vec![open[0], 999_999]));

    // "Off" of a tweak WinBlast never changed: named as unrecorded, nothing written.
    let (count, unrecorded) = c.undo_tweaks(&ids).unwrap();
    assert_eq!((count, unrecorded), (0, ids.clone()));

    // Windows default is recorded too, so it can be undone.
    c.apply(&ids).unwrap();
    assert!(c.reset_to_default(&ids).unwrap() >= 1);
    assert_ne!(state_of(&mut c, "menu_show_delay"), TweakState::AlreadyOptimized);
}

#[test]
fn concurrent_clients_are_serialised_by_the_mutation_lock() {
    let sbx = SandboxEnv::new();
    let (name, _server) = start(&sbx);
    let before = sbx.registry_snapshot();

    // While this thread holds the mutation lock, a change from the agent must wait.
    let lock = winblast0::executor::engine::mutation_guard();
    let n = name.clone();
    let blocked = std::thread::spawn(move || connect(&n).apply(&["menu_show_delay".to_string()]).unwrap());
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(sbx.registry_snapshot(), before, "the agent changed the system while the lock was held");
    assert!(!blocked.is_finished());
    // A read-only request does not need the lock.
    connect(&name).ping().unwrap();
    drop(lock);
    let report = blocked.join().unwrap();
    assert_eq!(report.applied(), 1, "{report:?}");

    // Two windows at once: both batches run, one after the other, each with its own rows.
    let workers: Vec<_> = ["disable_settings_ads", "disable_taskbar_task_view"]
        .into_iter()
        .map(|id| {
            let n = name.clone();
            std::thread::spawn(move || connect(&n).apply(&[id.to_string()]).unwrap())
        })
        .collect();
    let mut batches = Vec::new();
    for w in workers {
        let report = w.join().unwrap();
        assert!(report.failed().is_empty(), "{report:?}");
        batches.push(report.batch_id);
    }
    assert_ne!(batches[0], batches[1]);

    let mut c = connect(&name);
    let all = ["menu_show_delay", "disable_settings_ads", "disable_taskbar_task_view"].map(String::from).to_vec();
    let (_, unrecorded) = c.undo_tweaks(&all).unwrap();
    assert!(unrecorded.is_empty(), "{unrecorded:?}");
    assert_eq!(sbx.registry_snapshot(), before);
}

#[test]
fn clients_from_another_exe_session_or_user_are_refused() {
    let sbx = SandboxEnv::new();
    let cases = [
        Expected { exe: r"C:\Windows\System32\notepad.exe".into(), ..me() },
        Expected { session: me().session + 1, ..me() },
        Expected { user_sid: "S-1-5-21-1-2-3-500".into(), ..me() },
    ];
    for expected in cases {
        let (name, server) = start_with(&sbx, expected, None);
        match AgentClient::connect_to_test_server(&name, Language::English) {
            Err(AgentError::Refused(ErrorCode::NotAllowed, _)) => {}
            other => panic!("expected a refusal, got {:?}", other.map(|c| c.agent_pid)),
        }
        assert_eq!(server.refused(), 1);
        server.stop();
    }
}

#[test]
fn only_one_agent_per_pipe_name() {
    let sbx = SandboxEnv::new();
    let (name, _server) = start(&sbx);
    let second = server::start(ServerConfig { pipe_name: name, tweaks: Arc::new(Vec::new()), ..config(&sbx, me(), None) });
    assert!(second.is_err(), "FILE_FLAG_FIRST_PIPE_INSTANCE must refuse a second server");
}

#[test]
fn shutdown_request_and_idle_time_end_the_agent() {
    let sbx = SandboxEnv::new();
    let (name, server) = start(&sbx);
    connect(&name).shutdown().unwrap();
    server.wait();
    assert!(matches!(AgentClient::connect(&name, Language::English), Err(AgentError::NotRunning)));

    // Idle: ends once no window is connected and nothing was asked for the idle time.
    let (name, server) = start_with(&sbx, me(), Some(Duration::from_millis(800)));
    let started = Instant::now();
    let mut c = connect(&name);
    std::thread::sleep(Duration::from_millis(1500));
    c.ping().expect("a connected window keeps the agent");
    drop(c);
    server.wait();
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(matches!(AgentClient::connect(&name, Language::English), Err(AgentError::NotRunning)));
}

#[test]
fn a_full_scan_fits_in_one_reply() {
    let sbx = SandboxEnv::new();
    let (name, _server) = start(&sbx);
    let results = connect(&name).scan().unwrap();
    assert_eq!(results.len(), winblast0::core::risk::load_embedded_rules().len());
    let size = serde_json::to_vec(&Reply::ScanDone(results)).unwrap().len();
    assert!(size < protocol::MAX_REPLY / 2, "scan reply is {size} bytes");
}

#[test]
fn the_window_does_not_talk_to_a_server_without_administrator_rights() {
    if winblast0::core::elevation::is_elevated() {
        eprintln!("skipped: elevated, the test server would be administrator-owned");
        return;
    }
    // A program of the user that took the pipe name first (here: the test server, unelevated).
    let sbx = SandboxEnv::new();
    let (name, server) = start(&sbx);
    match AgentClient::connect(&name, Language::English) {
        Err(AgentError::NotTheAgent(why)) => assert!(why.contains("administrator"), "{why}"),
        other => panic!("expected NotTheAgent, got {:?}", other.map(|c| c.agent_pid)),
    }
    // Nothing was sent: the server saw no Hello, so it neither refused nor served anyone.
    assert_eq!((server.refused(), server.active()), (0, 0));
}

#[test]
fn silent_and_slow_connections_are_dropped_and_do_not_block_others() {
    let sbx = SandboxEnv::new();
    let (name, server) = start(&sbx);
    // Every pipe instance held by a client that sends nothing, or half a length.
    let mut held = Vec::new();
    for i in 0..8 {
        let handle = win::open_client(&name, Duration::from_secs(5)).unwrap();
        let mut pipe = win::ClientPipe { handle, deadline: Instant::now() + Duration::from_secs(5) };
        if i % 2 == 1 {
            pipe.write_all(&[1, 0]).unwrap();
        }
        held.push(pipe);
    }
    // A real window still gets in, once the agent dropped the silent ones.
    let started = Instant::now();
    let mut c = connect(&name);
    c.ping().unwrap();
    assert!(started.elapsed() < server::FIRST_MESSAGE_TIMEOUT + Duration::from_secs(4), "{:?}", started.elapsed());
    assert_eq!(server.active(), 1, "only the checked window counts");
    // The silent ones were disconnected: reading gives end of file or an error, never a reply.
    for mut pipe in held {
        pipe.deadline = Instant::now() + Duration::from_secs(5);
        assert!(protocol::read_frame(&mut pipe, 1 << 20).is_err());
    }
}

#[test]
fn a_large_first_message_is_refused_before_the_checks() {
    let sbx = SandboxEnv::new();
    let (name, server) = start(&sbx);
    let over = ((protocol::MAX_FIRST_REQUEST + 1) as u32).to_le_bytes().to_vec();
    assert!(matches!(raw_exchange(&name, &[over]), Reply::Error { code: ErrorCode::TooLarge, .. }));
    assert_eq!(server.refused(), 1);
}

#[test]
fn idle_unchecked_connections_do_not_keep_the_agent() {
    let sbx = SandboxEnv::new();
    let (name, server) = start_with(&sbx, me(), Some(Duration::from_millis(500)));
    // Held open, never says anything; with a deadline of its own far away.
    let _silent = win::open_client(&name, Duration::from_secs(5)).unwrap();
    let started = Instant::now();
    server.wait();
    assert!(started.elapsed() < Duration::from_secs(10), "{:?}", started.elapsed());
}

#[test]
fn expert_tweaks_are_refused_through_the_pipe() {
    let sbx = SandboxEnv::new();
    let (name, _server) = start(&sbx);
    let before = sbx.registry_snapshot();
    let expert: Vec<String> =
        winblast0::core::risk::load_embedded_rules().into_iter().filter(|t| t.is_expert()).map(|t| t.id).collect();
    let mut c = connect(&name);
    for got in [c.apply(&expert).err(), c.reset_to_default(&expert).err(), c.undo_tweaks(&expert).err()] {
        assert!(matches!(got, Some(AgentError::Refused(ErrorCode::ExpertTweak, _))), "{got:?}");
    }
    assert_eq!(sbx.registry_snapshot(), before);
    // The window never sends them in the first place.
    let r = winblast0::agent::route::route(&expert, &winblast0::core::risk::load_embedded_rules(), c.same_profile);
    assert!(r.agent.is_empty() && r.blocked());
}

#[test]
fn under_another_account_per_user_tweaks_are_made_by_the_window_in_its_own_ledger() {
    use winblast0::core::risk::WriteScope;
    let sbx = SandboxEnv::new();
    // The agent runs as another account (Administrator Protection): its HKCU is not the user's.
    let other = ServerConfig { agent_user_sid: "S-1-5-21-9-9-9-1002".into(), ..config(&sbx, me(), None) };
    let (name, _server) = start_config(other);
    let mut c = connect(&name);
    assert!(!c.same_profile);
    let tweaks = winblast0::core::risk::load_embedded_rules();
    let ids = vec!["menu_show_delay".to_string()];
    assert_eq!(tweaks.iter().find(|t| t.id == ids[0]).unwrap().write_scope(), WriteScope::PerUser);
    let before = sbx.registry_snapshot();

    // The agent refuses the user's settings...
    assert!(matches!(c.apply(&ids), Err(AgentError::Refused(ErrorCode::OtherProfile, _))));
    assert_eq!(sbx.registry_snapshot(), before);
    // ...so the window makes them itself, recorded with the exact prior values in its own ledger.
    let r = winblast0::agent::route::route(&ids, &tweaks, c.same_profile);
    assert_eq!((r.window.clone(), r.agent.len(), r.blocked()), (ids.clone(), 0, false));
    let user_ledger_path = sbx.default_ledger_path().with_file_name(winblast0::core::data_dir::USER_LEDGER_FILE);
    let user_ledger = StateLedger::new(&user_ledger_path).unwrap();
    let report = winblast0::executor::engine::apply_batch_with(&r.window, &tweaks, &user_ledger, &sbx);
    assert_eq!(report.applied(), 1, "{report:?}");
    assert!(!user_ledger.get_history().unwrap().is_empty());
    assert!(StateLedger::new(&sbx.default_ledger_path()).unwrap().get_history().unwrap().is_empty(), "the agent recorded nothing");
    let (count, unrecorded) = winblast0::executor::engine::undo_tweaks_by_id_with(&r.window, &user_ledger, &sbx).unwrap();
    assert!(count >= 1 && unrecorded.is_empty());
    assert_eq!(sbx.registry_snapshot(), before, "undo from the per-user ledger restores every byte");

    // Machine tweaks still go to the agent; mixed ones are refused by both sides.
    let machine = tweaks.iter().find(|t| t.write_scope() == WriteScope::Machine && !t.is_expert()).unwrap().id.clone();
    assert!(c.apply(std::slice::from_ref(&machine)).is_ok());
    let mixed = tweaks.iter().find(|t| t.write_scope() == WriteScope::Mixed && !t.is_expert()).unwrap().id.clone();
    assert!(matches!(c.apply(std::slice::from_ref(&mixed)), Err(AgentError::Refused(ErrorCode::OtherProfile, _))));
    assert!(winblast0::agent::route::route(&[mixed], &tweaks, false).blocked());
}

