//! Messages between the window and the agent, and how they travel over the pipe.
//!
//! Every message is a 4-byte little-endian length followed by that many bytes of JSON. Requests
//! name things (tweak ids from the embedded catalog, ledger row ids), never registry paths, files
//! or commands: the agent looks the actions up itself, so a hijacked window cannot choose where
//! the agent writes.

use std::io::{Read, Write};

use serde::{Deserialize, Serialize};

use crate::core::i18n::Language;
use crate::executor::engine::BatchReport;
use crate::scanner::ScanResult;

/// Raised when a message's shape or meaning changes. Window and agent must match exactly.
pub const PROTOCOL_VERSION: u32 = 2;

/// Largest request the agent reads. A larger one is refused and the connection closed.
pub const MAX_REQUEST: usize = 1024 * 1024;

/// Largest first message: it is read before the client is checked, so it is kept small (a
/// `Hello` is under 100 bytes).
pub const MAX_FIRST_REQUEST: usize = 4 * 1024;

/// Largest reply the window reads. A full scan of the catalog is about a quarter of this.
pub const MAX_REPLY: usize = 8 * 1024 * 1024;

/// Most tweak ids or ledger ids in one request (the catalog has a few hundred tweaks).
pub const MAX_IDS: usize = 2048;

/// What the window asks the agent to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    /// Must be the first message of a connection. `program` is the window's version
    /// (`CARGO_PKG_VERSION`); `language` is used for error texts in replies.
    Hello { protocol: u32, program: String, language: Language },
    Ping,
    /// Read the state of every catalog tweak. Changes nothing.
    Scan,
    /// Apply these catalog tweaks as one batch.
    ApplyTweaks { ids: Vec<String> },
    /// "Off": put back the values recorded before WinBlast changed these tweaks.
    UndoTweaks { ids: Vec<String> },
    /// Undo these rows of the undo history.
    UndoChanges { ledger_ids: Vec<i64> },
    /// Set these tweaks to the Windows defaults from the catalog (recorded, so it can be undone).
    ResetToDefault { ids: Vec<String> },
    /// End the agent.
    Shutdown,
}

impl Request {
    /// Changes the system (runs under the mutation lock and the undo ledger).
    pub fn mutates(&self) -> bool {
        matches!(
            self,
            Request::ApplyTweaks { .. }
                | Request::UndoTweaks { .. }
                | Request::UndoChanges { .. }
                | Request::ResetToDefault { .. }
        )
    }
}

/// Why the agent refused or could not do a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCode {
    /// The connecting process is not this program in the agent's session as its user.
    NotAllowed,
    /// Protocol or program version differ between window and agent.
    VersionMismatch,
    /// The first message was not `Hello`.
    NoHello,
    /// The message was larger than [`MAX_REQUEST`].
    TooLarge,
    /// The message could not be read as a request, or had too many ids.
    BadRequest,
    /// A tweak id is not in the embedded catalog. Nothing was changed.
    UnknownTweak,
    /// The change was tried and the engine reported an error.
    Engine,
    /// The undo history could not be opened.
    Ledger,
    /// The connecting user is not an administrator. Nothing is served.
    NotAdministrator,
    /// An Expert tweak (it weakens a Windows protection) or a history row of one. The agent never
    /// changes these: the window does it with its own administrator prompt. Nothing was changed.
    ExpertTweak,
    /// The agent runs under another Windows account than the signed-in user (Administrator
    /// Protection), so its `HKCU` is not the user's: tweaks that write the user's settings are
    /// refused. Nothing was changed.
    OtherProfile,
}

/// The agent's answer to one request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Reply {
    /// `same_profile`: the agent runs as the session's user, so its `HKCU` is the user's. When
    /// false, the window applies per-user tweaks itself.
    Hello { protocol: u32, program: String, pid: u32, same_profile: bool },
    Pong,
    ScanDone(Vec<ScanResult>),
    Batch(BatchReport),
    /// Undo of tweaks: rows undone, and the tweaks that had no recorded earlier value.
    Undone { count: usize, unrecorded: Vec<String> },
    /// Undo of history rows: rows undone, and the ids that were not undoable rows.
    ChangesUndone { count: usize, skipped: Vec<i64> },
    /// Reset to Windows defaults: values written.
    Reset { count: usize },
    Bye,
    Error { code: ErrorCode, message: String },
}

/// Reading a framed message failed.
#[derive(Debug)]
pub enum FrameError {
    /// The announced length is over the limit; the message body was not read.
    TooLarge(usize),
    Io(std::io::Error),
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FrameError::TooLarge(n) => write!(f, "message of {n} bytes is over the limit"),
            FrameError::Io(e) => write!(f, "{e}"),
        }
    }
}

/// Write one framed message.
pub fn write_frame(w: &mut impl Write, body: &[u8]) -> std::io::Result<()> {
    let len = u32::try_from(body.len())
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "message too large"))?;
    let mut buf = Vec::with_capacity(4 + body.len());
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(body);
    w.write_all(&buf)?;
    w.flush()
}

/// Read one framed message of at most `max` bytes.
pub fn read_frame(r: &mut impl Read, max: usize) -> Result<Vec<u8>, FrameError> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len).map_err(FrameError::Io)?;
    let len = u32::from_le_bytes(len) as usize;
    if len > max {
        return Err(FrameError::TooLarge(len));
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body).map_err(FrameError::Io)?;
    Ok(body)
}

/// Serialize and send a message.
pub fn send<T: Serialize>(w: &mut impl Write, msg: &T) -> std::io::Result<()> {
    let body = serde_json::to_vec(msg).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    write_frame(w, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip_and_oversized_ones_are_refused_before_reading() {
        let mut buf = Vec::new();
        send(&mut buf, &Request::ApplyTweaks { ids: vec!["menu_show_delay".into()] }).unwrap();
        let body = read_frame(&mut buf.as_slice(), MAX_REQUEST).unwrap();
        let back: Request = serde_json::from_slice(&body).unwrap();
        assert_eq!(back, Request::ApplyTweaks { ids: vec!["menu_show_delay".into()] });
        assert!(back.mutates() && !Request::Scan.mutates() && !Request::Shutdown.mutates());

        // Only the length is read: a huge announced size never allocates.
        let huge = (u32::MAX).to_le_bytes();
        assert!(matches!(read_frame(&mut huge.as_slice(), MAX_REQUEST), Err(FrameError::TooLarge(_))));
        let just_over = ((MAX_REQUEST + 1) as u32).to_le_bytes();
        assert!(matches!(read_frame(&mut just_over.as_slice(), MAX_REQUEST), Err(FrameError::TooLarge(n)) if n == MAX_REQUEST + 1));
        // A cut message is an I/O error, not a partial request.
        let mut cut = Vec::new();
        write_frame(&mut cut, b"{\"Ping\"").unwrap();
        cut.truncate(cut.len() - 2);
        assert!(matches!(read_frame(&mut cut.as_slice(), MAX_REQUEST), Err(FrameError::Io(_))));
    }

    #[test]
    fn requests_carry_no_paths() {
        // The wire form of each request: only ids and versions, no field that could hold a path.
        let all = [
            Request::Hello { protocol: 1, program: "2.0.0".into(), language: Language::English },
            Request::Ping,
            Request::Scan,
            Request::ApplyTweaks { ids: vec![] },
            Request::UndoTweaks { ids: vec![] },
            Request::UndoChanges { ledger_ids: vec![] },
            Request::ResetToDefault { ids: vec![] },
            Request::Shutdown,
        ];
        for r in all {
            let text = serde_json::to_string(&r).unwrap();
            for word in ["path", "hive", "file", "command", "key"] {
                assert!(!text.to_lowercase().contains(word), "{text} has a field named like {word}");
            }
        }
    }
}
