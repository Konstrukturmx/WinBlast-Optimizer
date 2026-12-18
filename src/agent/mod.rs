//! 2.0 "two processes": the elevated agent and its named pipe.
//!
//! `winblast0.exe agent` runs without a window, needs administrator rights, owns the undo ledger
//! and makes the machine changes for a window that runs with normal rights. Requests name things
//! (tweak ids, history rows), never paths; the agent checks every connecting process (same exe,
//! same session, the session's user). See DEVELOPMENT.md → "Agent and pipe".
//!
//! This is the foundation: the single elevated process stays the default. The window uses the
//! agent only when the Settings switch is on and the window runs without administrator rights.
//!
//! Engine layer: may use the engine, never the window (`tests/layering.rs`).

pub mod checks;
pub mod client;
pub mod protocol;
pub mod route;
pub mod server;
pub mod win;

use std::sync::Arc;
use std::time::Duration;

/// Command-line word that starts the agent.
pub const AGENT_ARG: &str = "agent";

/// The agent ends this long after the last window disconnected and no request came.
pub const IDLE_EXIT: Duration = Duration::from_secs(60);

/// `winblast0.exe agent`.
pub fn is_agent_invocation(args: &[String]) -> bool {
    args.first().is_some_and(|a| a.eq_ignore_ascii_case(AGENT_ARG))
}

/// Pipe name for a session: one agent per signed-in session.
pub fn pipe_name_for(session: u32) -> String {
    format!(r"\\.\pipe\WinBlast0-agent-{session}")
}

/// This session's pipe name.
pub fn pipe_name() -> Option<String> {
    win::current_session().map(pipe_name_for)
}

/// Run the agent until the window has gone (and a minute passed) or a window asks it to stop.
/// Returns the process exit code.
pub fn run() -> i32 {
    use crate::backend::{RealBackend, SystemBackend};
    if !crate::core::elevation::is_elevated() {
        tracing::error!("agent: needs administrator rights; not started");
        return 2;
    }
    let (Some(session), Some(exe)) = (win::current_session(), win::own_exe()) else {
        tracing::error!("agent: own session or path could not be read; not started");
        return 3;
    };
    // The session's user, not the agent's own account: with Administrator Protection the agent
    // runs under a separate hidden account. Without a desktop shell, fall back to the agent's own
    // user (classic UAC: the same person).
    let (Some(user_sid), Some(agent_user_sid)) = (win::session_user_sid().or_else(win::own_user_sid), win::own_user_sid()) else {
        tracing::error!("agent: the session's user could not be read; not started");
        return 3;
    };
    let config = server::ServerConfig {
        pipe_name: pipe_name_for(session),
        expected: checks::Expected { exe, session, user_sid },
        agent_user_sid,
        backend: Arc::new(RealBackend),
        tweaks: Arc::new(crate::core::risk::load_embedded_rules()),
        ledger_path: RealBackend.default_ledger_path(),
        idle_exit: Some(IDLE_EXIT),
    };
    tracing::info!("agent v{} serving session {session}", env!("CARGO_PKG_VERSION"));
    match server::start(config) {
        Ok(server) => {
            server.wait();
            tracing::info!("agent: stopped");
            0
        }
        Err(e) => {
            // Usually another agent already holds the name (FILE_FLAG_FIRST_PIPE_INSTANCE).
            tracing::error!("agent: pipe could not be created: {e}");
            4
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_word_is_recognised_and_the_name_carries_the_session() {
        assert!(is_agent_invocation(&["agent".into()]));
        assert!(is_agent_invocation(&["AGENT".into(), "x".into()]));
        assert!(!is_agent_invocation(&[]));
        assert!(!is_agent_invocation(&["cli".into(), "agent".into()]));
        assert_eq!(pipe_name_for(3), r"\\.\pipe\WinBlast0-agent-3");
    }
}
