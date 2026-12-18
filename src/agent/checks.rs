//! Who may talk to the agent: the decisions, as small pure functions. The Win32 reading of the
//! facts is in `win.rs`.
//!
//! A connection is allowed only when all four hold:
//! - the client process runs the agent's own exe (same file path),
//! - it is in the agent's Windows session,
//! - its token's user is the session's user,
//! - that user is a member of Administrators (a standard user who had an administrator type a
//!   password into the UAC prompt must not get the agent's rights).
//!
//! What this proves is "same user, same session", not "our code": any program of that user can
//! start the installed exe or inject into it. That is why the agent also refuses Expert tweaks
//! (see `server.rs`): nothing it does may weaken a Windows protection.
//!
//! The window checks the server too ([`check_server`]): same session, and the pipe is owned by
//! Administrators or SYSTEM or served by an elevated process, which a program without
//! administrator rights cannot fake.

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
    /// The client's user is a member of Administrators (enabled or deny-only).
    pub administrator: Option<bool>,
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
    /// The session's user is not an administrator (or that could not be read).
    NotAdministrator,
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
            Refusal::NotAdministrator => write!(f, "the client's user is not an administrator"),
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
    if facts.administrator != Some(true) {
        return Err(Refusal::NotAdministrator);
    }
    Ok(())
}

/// What the window read about the server end of the pipe.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ServerFacts {
    pub pid: u32,
    pub exe: Option<String>,
    pub session: Option<u32>,
    /// Owner of the pipe object (SID text).
    pub owner_sid: Option<String>,
    /// The server process's token is elevated. `None` = could not be read (another account).
    pub elevated: Option<bool>,
}

/// Why the window does not trust the pipe's server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerRefusal {
    OtherSession(Option<u32>),
    /// Neither owned by Administrators or SYSTEM nor served by an elevated process: a program
    /// without administrator rights took the name.
    NotProtected { owner: Option<String> },
    /// The server runs another program than this window.
    OtherExe(String),
}

impl std::fmt::Display for ServerRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ServerRefusal::OtherSession(s) => write!(f, "the pipe's server is in another session ({s:?})"),
            ServerRefusal::NotProtected { owner } => {
                write!(f, "the pipe's server has no administrator rights (owner {})", owner.as_deref().unwrap_or("unknown"))
            }
            ServerRefusal::OtherExe(p) => write!(f, "the pipe's server runs another program ({p})"),
        }
    }
}

/// The window's decision about the pipe's server, before anything is sent: it must be in the
/// window's session, and the pipe must be owned by Administrators or SYSTEM, or its process be
/// elevated. Both need administrator rights to fake. When the server's exe can be read it must be
/// the window's own (with Administrator Protection it may not be readable; the first two checks
/// still hold).
pub fn check_server(facts: &ServerFacts, own_session: u32, own_exe: &str) -> Result<(), ServerRefusal> {
    if facts.session != Some(own_session) {
        return Err(ServerRefusal::OtherSession(facts.session));
    }
    let admin_owner = facts
        .owner_sid
        .as_deref()
        .is_some_and(|o| same_sid(o, super::win::ADMINISTRATORS_SID) || same_sid(o, super::win::SYSTEM_SID));
    if !admin_owner && facts.elevated != Some(true) {
        return Err(ServerRefusal::NotProtected { owner: facts.owner_sid.clone() });
    }
    if let Some(exe) = &facts.exe {
        if !same_exe(exe, own_exe) {
            return Err(ServerRefusal::OtherExe(exe.clone()));
        }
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
            administrator: Some(true),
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
            (ClientFacts { administrator: None, ..good() }, Refusal::NotAdministrator),
        ] {
            assert_eq!(check_client(&f, &e), Err(why));
        }
    }

    #[test]
    fn a_standard_user_is_refused_even_as_the_session_user() {
        // A standard user whose agent was started with an administrator's password: right exe,
        // session and user, but no administrator.
        let f = ClientFacts { administrator: Some(false), ..good() };
        assert_eq!(check_client(&f, &expected()), Err(Refusal::NotAdministrator));
    }

    fn server() -> ServerFacts {
        ServerFacts {
            pid: 7,
            exe: Some(r"C:\Program Files\WinBlast0\winblast0.exe".into()),
            session: Some(1),
            owner_sid: Some("S-1-5-32-544".into()),
            elevated: None,
        }
    }

    #[test]
    fn the_window_trusts_only_a_protected_server_in_its_session() {
        let own = r"C:\Program Files\WinBlast0\winblast0.exe";
        assert_eq!(check_server(&server(), 1, own), Ok(()));
        assert_eq!(check_server(&ServerFacts { owner_sid: Some("S-1-5-18".into()), ..server() }, 1, own), Ok(()));
        // Owned by the user (no administrator rights) but elevated: the default owner policy
        // "object creator" makes elevated admins own their objects.
        let by_user = ServerFacts { owner_sid: Some("S-1-5-21-1-2-3-1001".into()), ..server() };
        assert_eq!(check_server(&ServerFacts { elevated: Some(true), ..by_user.clone() }, 1, own), Ok(()));
        // A squatter: owned by the user, not elevated or unknown.
        for elevated in [Some(false), None] {
            let squat = ServerFacts { elevated, ..by_user.clone() };
            assert!(matches!(check_server(&squat, 1, own), Err(ServerRefusal::NotProtected { .. })));
        }
        assert!(matches!(check_server(&ServerFacts { owner_sid: None, ..server() }, 1, own), Err(ServerRefusal::NotProtected { .. })));
        // Another session, or unknown.
        assert_eq!(check_server(&ServerFacts { session: Some(2), ..server() }, 1, own), Err(ServerRefusal::OtherSession(Some(2))));
        assert_eq!(check_server(&ServerFacts { session: None, ..server() }, 1, own), Err(ServerRefusal::OtherSession(None)));
        // Another program, when readable; unreadable is left to the two checks above.
        let other = ServerFacts { exe: Some(r"C:\Users\x\evil.exe".into()), ..server() };
        assert!(matches!(check_server(&other, 1, own), Err(ServerRefusal::OtherExe(_))));
        assert_eq!(check_server(&ServerFacts { exe: None, ..server() }, 1, own), Ok(()));
    }
}
