//! The real elevated agent against real Windows (2.0 two processes). Guarded three times: the
//! "vm-tests" feature, WINBLAST_VM_AGGRESSIVE=1 and a VM BIOS. Run only in a disposable VM with
//! classic UAC (not Administrator Protection), elevated, one test at a time:
//!   WINBLAST_VM_AGGRESSIVE=1 cargo test --features vm-tests --test vm_agent -- --test-threads=1 --nocapture
//!
//! The test program plays both parts, because the agent only talks to its own exe: it starts a
//! copy of itself elevated as the agent (`child_agent`), then a copy with a basic-user token
//! (`runas /trustlevel:0x20000`) as the window (`child_window`). A copy under another file name
//! must be refused. The part each child plays is in a file next to the exe.
#![cfg(feature = "vm-tests")]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use winblast0::agent::client::{AgentClient, AgentError};
use winblast0::agent::protocol::ErrorCode;
use winblast0::backend::{RealBackend, SystemBackend};
use winblast0::core::i18n::Language;
use winblast0::core::process::SilentCommand;
use winblast0::executor::engine::TweakOutcome;
use winblast0::scanner::TweakState;
use winreg::enums::*;
use winreg::RegKey;

const TWEAK: &str = "menu_show_delay";

fn guard() -> bool {
    if std::env::var("WINBLAST_VM_AGGRESSIVE").ok().as_deref() != Some("1") {
        eprintln!("skipped: WINBLAST_VM_AGGRESSIVE != 1");
        return false;
    }
    let bios = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\BIOS")
        .and_then(|k| k.get_value::<String, _>("SystemProductName"))
        .unwrap_or_default();
    assert!(
        bios.contains("Virtual Machine") || bios.contains("VMware") || bios.contains("VirtualBox"),
        "refusing to run agent tests on a non-VM host (SystemProductName = {bios:?})"
    );
    assert!(RealBackend.is_elevated(), "agent VM tests need an elevated token");
    true
}

fn exe() -> PathBuf {
    std::env::current_exe().unwrap()
}

fn role_file(exe: &Path) -> PathBuf {
    exe.with_file_name("vm_agent_role.txt")
}

fn result_file(exe: &Path) -> PathBuf {
    exe.with_file_name("vm_agent_result.txt")
}

/// The part this process plays, if it was started as a child.
fn role() -> String {
    std::fs::read_to_string(role_file(&exe())).unwrap_or_default().trim().to_string()
}

fn report(text: &str) {
    std::fs::write(result_file(&exe()), text).unwrap();
}

/// Child: the real agent (elevated, RealBackend, the real ledger).
#[test]
fn child_agent() {
    if role() != "agent" {
        return;
    }
    std::process::exit(winblast0::agent::run());
}

/// Child: a window without administrator rights. Applies and undoes a tweak through the agent.
#[test]
fn child_window() {
    match role().as_str() {
        "window" => {}
        "squatter" => {
            // A program without administrator rights takes the agent's pipe name first.
            let sbx = winblast0::backend::SandboxEnv::new();
            let me = winblast0::agent::win::own_user_sid().unwrap();
            let config = winblast0::agent::server::ServerConfig {
                pipe_name: winblast0::agent::pipe_name().unwrap(),
                expected: winblast0::agent::checks::Expected {
                    exe: winblast0::agent::win::own_exe().unwrap(),
                    session: winblast0::agent::win::current_session().unwrap(),
                    user_sid: me.clone(),
                },
                agent_user_sid: me,
                backend: std::sync::Arc::new(sbx.clone()),
                tweaks: std::sync::Arc::new(Vec::new()),
                ledger_path: sbx.default_ledger_path(),
                idle_exit: Some(Duration::from_secs(20)),
            };
            let server = winblast0::agent::server::start(config).unwrap();
            report("squatting");
            server.wait();
            return;
        }
        "other" => {
            // A copy under another file name: the agent must refuse it. A raw connection, because
            // the client's own check (the server must run the same exe) would stop it first.
            use std::io::Write;
            use winblast0::agent::protocol::{self, Reply, Request, PROTOCOL_VERSION};
            let name = winblast0::agent::pipe_name().unwrap();
            let handle = winblast0::agent::win::open_client(&name, Duration::from_secs(5)).unwrap();
            let mut pipe = winblast0::agent::win::ClientPipe { handle, deadline: Instant::now() + Duration::from_secs(10) };
            let mut hello = Vec::new();
            let req = Request::Hello { protocol: PROTOCOL_VERSION, program: env!("CARGO_PKG_VERSION").into(), language: Language::English };
            protocol::send(&mut hello, &req).unwrap();
            pipe.write_all(&hello).unwrap();
            let reply = protocol::read_frame(&mut pipe, 1 << 20).ok().and_then(|b| serde_json::from_slice::<Reply>(&b).ok());
            report(if matches!(reply, Some(Reply::Error { code: ErrorCode::NotAllowed, .. })) { "refused" } else { "allowed" });
            return;
        }
        _ => return,
    }
    let outcome = (|| -> Result<(), String> {
        if winblast0::core::elevation::is_elevated() {
            return Err("the window child is elevated".into());
        }
        let name = winblast0::agent::pipe_name().ok_or("no session")?;
        let mut c = AgentClient::connect(&name, Language::English).map_err(|e| e.to_string())?;
        let state = |c: &mut AgentClient| -> Result<TweakState, String> {
            let scan = c.scan().map_err(|e| e.to_string())?;
            Ok(scan.into_iter().find(|r| r.tweak_id == TWEAK).ok_or("tweak not scanned")?.current_state)
        };
        let before = state(&mut c)?;
        if before == TweakState::AlreadyOptimized {
            return Err("the VM already has the tweak applied; use a fresh checkpoint".into());
        }
        let report = c.apply(&[TWEAK.to_string()]).map_err(|e| e.to_string())?;
        if !matches!(report.results.first(), Some((_, TweakOutcome::Applied { verified: true, .. }))) {
            return Err(format!("apply: {report:?}"));
        }
        if state(&mut c)? != TweakState::AlreadyOptimized {
            return Err("not applied after apply".into());
        }
        let (count, unrecorded) = c.undo_tweaks(&[TWEAK.to_string()]).map_err(|e| e.to_string())?;
        if count == 0 || !unrecorded.is_empty() {
            return Err(format!("undo: {count} {unrecorded:?}"));
        }
        if state(&mut c)? != before {
            return Err("undo did not restore the earlier state".into());
        }
        // Paths are not a request: an id that is a registry path is refused.
        match c.apply(&[r"HKLM\SYSTEM\CurrentControlSet\Services\x".to_string()]) {
            Err(AgentError::Refused(ErrorCode::UnknownTweak, _)) => {}
            other => return Err(format!("a path as id was not refused: {:?}", other.map(|r| r.results))),
        }
        // Expert tweaks (they weaken a Windows protection) are never made by the agent.
        match c.apply(&["disable_spectre_meltdown_mitigations".to_string()]) {
            Err(AgentError::Refused(ErrorCode::ExpertTweak, _)) => {}
            other => return Err(format!("an Expert tweak was not refused: {:?}", other.map(|r| r.results))),
        }
        // Classic UAC: the agent runs as the session's user.
        if !c.same_profile {
            return Err("classic UAC, but the agent reports another profile".into());
        }
        Ok(())
    })();
    report(&match outcome {
        Ok(()) => "ok".to_string(),
        Err(e) => format!("failed: {e}"),
    });
}

fn wait_for_result(exe: &Path, within: Duration) -> String {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if let Ok(text) = std::fs::read_to_string(result_file(exe)) {
            if !text.is_empty() {
                return text;
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    "no result".into()
}

/// Start `exe --exact <test>` with a basic-user (non-elevated) token through runas.
fn run_unelevated(exe: &Path, test: &str) {
    let line = format!("\"{}\" --exact {test} --nocapture", exe.display());
    SilentCommand::new("runas.exe").args(["/trustlevel:0x20000", &line]).status().unwrap();
}

#[test]
fn real_agent_serves_a_non_elevated_window_and_refuses_another_exe() {
    if !guard() {
        return;
    }
    let exe = exe();
    let _ = std::fs::remove_file(result_file(&exe));
    std::fs::write(role_file(&exe), "agent").unwrap();
    let mut agent = SilentCommand::new(&exe).args(["--exact", "child_agent", "--nocapture"]).spawn().unwrap();

    // Wait for the pipe (the elevated parent runs the same exe as the same user, so it may talk).
    let name = winblast0::agent::pipe_name().unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut probe = loop {
        match AgentClient::connect(&name, Language::English) {
            Ok(c) => break c,
            Err(AgentError::NotRunning) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => panic!("agent did not start: {e}"),
        }
    };
    probe.ping().unwrap();
    assert_eq!(probe.agent_pid, agent.id());

    // A non-elevated window: apply and undo through the agent.
    std::fs::write(role_file(&exe), "window").unwrap();
    run_unelevated(&exe, "child_window");
    let window = wait_for_result(&exe, Duration::from_secs(180));
    let _ = std::fs::remove_file(result_file(&exe));

    // The same program under another file name is refused.
    let other = exe.with_file_name("vm_agent_other.exe");
    std::fs::copy(&exe, &other).unwrap();
    std::fs::write(role_file(&exe), "other").unwrap();
    SilentCommand::new(&other).args(["--exact", "child_window", "--nocapture"]).status().unwrap();
    let other_result = wait_for_result(&exe, Duration::from_secs(60));

    let _ = std::fs::remove_file(role_file(&exe));
    probe.shutdown().unwrap();
    let ended = agent.wait().unwrap();
    let _ = std::fs::remove_file(&other);
    assert_eq!(window, "ok", "the non-elevated window through the agent");
    assert_eq!(other_result, "refused", "a process from another exe path");
    assert!(ended.success(), "the agent ends cleanly on Shutdown: {ended:?}");
}

#[test]
fn the_agent_refuses_to_start_without_admin_rights() {
    if !guard() {
        return;
    }
    let exe = exe();
    std::fs::write(role_file(&exe), "agent").unwrap();
    // Without elevation `agent::run` returns 2 at once and opens no pipe.
    let line = format!("\"{}\" --exact child_agent --nocapture", exe.display());
    SilentCommand::new("runas.exe").args(["/trustlevel:0x20000", &line]).status().unwrap();
    std::thread::sleep(Duration::from_secs(5));
    let _ = std::fs::remove_file(role_file(&exe));
    let name = winblast0::agent::pipe_name().unwrap();
    assert!(matches!(AgentClient::connect(&name, Language::English), Err(AgentError::NotRunning)));
}

#[test]
fn the_window_does_not_trust_a_pipe_taken_by_a_program_without_admin_rights() {
    if !guard() {
        return;
    }
    let exe = exe();
    let _ = std::fs::remove_file(result_file(&exe));
    std::fs::write(role_file(&exe), "squatter").unwrap();
    run_unelevated(&exe, "child_window");
    assert_eq!(wait_for_result(&exe, Duration::from_secs(60)), "squatting");
    let _ = std::fs::remove_file(role_file(&exe));
    let name = winblast0::agent::pipe_name().unwrap();
    // The real window's check: same session, but neither administrator-owned nor elevated.
    match AgentClient::connect(&name, Language::English) {
        Err(AgentError::NotTheAgent(_)) => {}
        other => panic!("a squatting pipe was trusted: {:?}", other.map(|c| c.agent_pid)),
    }
    // It ends by itself (idle); wait so the next test finds the name free.
    std::thread::sleep(Duration::from_secs(25));
}

