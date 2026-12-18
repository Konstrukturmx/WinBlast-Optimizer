//! Who may talk to the agent: the decisions, as small pure functions. The Win32 reading of the
//! facts is in `win.rs`.
//!
//! A connection is allowed only when all three hold:
//! - the client process runs the agent's own exe (same file path),
//! - it is in the agent's Windows session,
//! - its token's user is the session's user.

use std::path::Path;

/// What the agent expects of every client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    /// Full path of the agent's own exe.
    pub exe: String,
    /// Windows session the agent serves.
    pub session: u32,
    /// SID (`S-1-5-21-…`) of the user signed in to that session.
    pub user_sid: String,
}

/// What was read about one client. `None` = could not be read (refused).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClientFacts {
    pub pid: u32,
    pub exe: Option<String>,
    pub session: Option<u32>,
    pub user_sid: Option<String>,
}

/// Why a client was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    UnknownExe,
    OtherExe(String),
    UnknownSession,
    OtherSession(u32),
    UnknownUser,
    OtherUser(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::UnknownExe => write!(f, "the program of the client could not be read"),
            Refusal::OtherExe(p) => write!(f, "the client runs another program ({p})"),
            Refusal::UnknownSession => write!(f, "the session of the client could not be read"),
            Refusal::OtherSession(s) => write!(f, "the client is in another session ({s})"),
            Refusal::UnknownUser => write!(f, "the user of the client could not be read"),
            Refusal::OtherUser(s) => write!(f, "the client runs as another user ({s})"),
        }
    }
}

/// Canonical form of an exe path for comparing: the `\\?\` prefix removed, `/` as `\`, no
/// trailing separator, lower case (Windows paths are case-insensitive).
pub fn normalize_exe_path(path: &str) -> String {
    let p = path.trim();
    let p = p.strip_prefix(r"\\?\UNC\").map(|rest| format!(r"\\{rest}")).unwrap_or_else(|| {
        p.strip_prefix(r"\\?\").or_else(|| p.strip_prefix(r"\??\")).unwrap_or(p).to_string()
    });
    p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// The two paths name the same exe. Both are canonicalised by the file system first when
/// possible (resolves `..`, short 8.3 names and links), then compared case-insensitively.
pub fn same_exe(a: &str, b: &str) -> bool {
    let canon = |p: &str| {
        std::fs::canonicalize(Path::new(p)).map(|c| c.to_string_lossy().into_owned()).unwrap_or_else(|_| p.to_string())
    };
    let (na, nb) = (normalize_exe_path(&canon(a)), normalize_exe_path(&canon(b)));
    !na.is_empty() && na == nb
}

/// SIDs compare case-insensitively (`S-1-5-…` is upper case by convention, but not always).
pub fn same_sid(a: &str, b: &str) -> bool {
    let a = a.trim();
    !a.is_empty() && a.eq_ignore_ascii_case(b.trim())
}

/// The decision for one connection.
pub fn check_client(facts: &ClientFacts, expected: &Expected) -> Result<(), Refusal> {
    let exe = facts.exe.as_deref().ok_or(Refusal::UnknownExe)?;
    if !same_exe(exe, &expected.exe) {
        return Err(Refusal::OtherExe(exe.to_string()));
    }
    let session = facts.session.ok_or(Refusal::UnknownSession)?;
    if session != expected.session {
        return Err(Refusal::OtherSession(session));
    }
    let user = facts.user_sid.as_deref().ok_or(Refusal::UnknownUser)?;
    if !same_sid(user, &expected.user_sid) {
        return Err(Refusal::OtherUser(user.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expected() -> Expected {
        Expected {
            exe: r"C:\Program Files\WinBlast0\winblast0.exe".into(),
            session: 1,
            user_sid: "S-1-5-21-1-2-3-1001".into(),
        }
    }

    fn good() -> ClientFacts {
        ClientFacts {
            pid: 42,
            exe: Some(r"c:\program files\winblast0\WINBLAST0.EXE".into()),
            session: Some(1),
            user_sid: Some("s-1-5-21-1-2-3-1001".into()),
        }
    }

    #[test]
    fn exe_paths_compare_without_case_prefix_or_slash_differences() {
        let a = r"C:\Program Files\WinBlast0\winblast0.exe";
        assert!(same_exe(a, r"\\?\c:\program files\winblast0\WinBlast0.exe"));
        assert!(same_exe(a, "C:/Program Files/WinBlast0/winblast0.exe"));
        assert!(same_exe(a, r"\??\C:\Program Files\WinBlast0\winblast0.exe"));
        assert!(!same_exe(a, r"C:\Users\x\Downloads\winblast0.exe"));
        assert!(!same_exe(a, r"C:\Program Files\WinBlast0\winblast0.exe.bak"));
        assert!(!same_exe("", ""), "an empty path never matches");
        assert_eq!(normalize_exe_path(r"\\?\UNC\server\share\w.exe"), r"\\server\share\w.exe");
    }

    #[test]
    fn real_paths_are_canonicalised_before_comparing() {
        let me = std::env::current_exe().unwrap();
        let dir = me.parent().unwrap();
        let name = me.file_name().unwrap().to_string_lossy();
        // `dir\.\..\<dir name>\exe` is the same file written differently.
        let roundabout = format!(
            r"{}\.\..\{}\{}",
            dir.display(),
            dir.file_name().unwrap().to_string_lossy(),
            name
        );
        assert!(same_exe(&me.to_string_lossy(), &roundabout));
    }

    #[test]
    fn the_right_client_is_allowed() {
        assert_eq!(check_client(&good(), &expected()), Ok(()));
    }

    #[test]
    fn another_exe_session_or_user_is_refused() {
        let e = expected();
        let mut f = good();
        f.exe = Some(r"C:\Users\x\evil.exe".into());
        assert!(matches!(check_client(&f, &e), Err(Refusal::OtherExe(_))));
        let mut f = good();
        f.session = Some(2);
        assert_eq!(check_client(&f, &e), Err(Refusal::OtherSession(2)));
        let mut f = good();
        f.user_sid = Some("S-1-5-21-9-9-9-500".into());
        assert!(matches!(check_client(&f, &e), Err(Refusal::OtherUser(_))));
    }

    #[test]
    fn facts_that_could_not_be_read_are_refused() {
        let e = expected();
        for (f, why) in [
            (ClientFacts { exe: None, ..good() }, Refusal::UnknownExe),
            (ClientFacts { session: None, ..good() }, Refusal::UnknownSession),
            (ClientFacts { user_sid: None, ..good() }, Refusal::UnknownUser),
            (ClientFacts { user_sid: Some(String::new()), ..good() }, Refusal::OtherUser(String::new())),
        ] {
            assert_eq!(check_client(&f, &e), Err(why));
        }
    }
}
