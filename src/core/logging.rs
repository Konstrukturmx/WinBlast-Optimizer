//! Log file, crash record and the diagnostics file for bug reports.
//!
//! The program has no console, so the log goes to a file: `%ProgramData%\WinBlast0\logs` when
//! elevated (only administrators can write there), `%LOCALAPPDATA%\WinBlast0\logs` otherwise.
//! Nothing is ever sent anywhere. The diagnostics file is made on the user's click and names no
//! person, PC or account.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// A log file is put aside at this size; with the ones kept that is 3 MB at most.
const MAX_BYTES: u64 = 1024 * 1024;
const FILE: &str = "winblast0.log";
const OLDER: [&str; 2] = ["winblast0.1.log", "winblast0.2.log"];

struct LogFile {
    dir: PathBuf,
    file: std::fs::File,
    written: u64,
}

impl LogFile {
    fn open(dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(FILE);
        if crate::core::trust::is_link(dir) || crate::core::trust::is_link(&path) {
            return Err(std::io::Error::other("the log is a link"));
        }
        let file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        let written = file.metadata()?.len();
        Ok(Self { dir: dir.to_path_buf(), file, written })
    }

    fn write(&mut self, bytes: &[u8]) {
        if self.written > 0 && self.written + bytes.len() as u64 > MAX_BYTES {
            let path = |name: &str| self.dir.join(name);
            let _ = std::fs::rename(path(OLDER[0]), path(OLDER[1]));
            let _ = std::fs::rename(path(FILE), path(OLDER[0]));
            match Self::open(&self.dir) {
                Ok(next) => *self = next,
                Err(_) => self.written = 0,
            }
        }
        if self.file.write_all(bytes).is_ok() {
            self.written += bytes.len() as u64;
        }
    }
}

static LOG: Mutex<Option<LogFile>> = Mutex::new(None);

/// Hands every finished line to the log file.
#[derive(Clone, Copy)]
struct ToFile;

impl Write for ToFile {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if cfg!(debug_assertions) {
            let _ = std::io::stderr().write_all(buf);
        }
        if let Some(log) = LOG.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
            log.write(buf);
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Start logging. Call once, first thing in `main`.
pub fn init() {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    let opened = log_dir().ok_or_else(|| std::io::Error::other("no folder")).and_then(|d| LogFile::open(&d));
    let problem = opened.as_ref().err().map(|e| e.to_string());
    *LOG.lock().unwrap_or_else(|p| p.into_inner()) = opened.ok();
    // Other libraries (the renderer, mostly) only report problems.
    let levels = tracing_subscriber::filter::Targets::new()
        .with_default(tracing::Level::WARN)
        .with_target("winblast0", tracing::Level::INFO);
    let lines = tracing_subscriber::fmt::layer().with_ansi(false).with_writer(|| ToFile);
    let _ = tracing_subscriber::registry().with(levels).with(lines).try_init();
    if let Some(e) = problem {
        tracing::warn!("no log file: {e}");
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        tracing::error!("crash in thread {}: {info}", thread.name().unwrap_or("?"));
        before(info);
    }));
}

/// Where the log of this process goes.
pub fn log_dir() -> Option<PathBuf> {
    use crate::core::backend::{RealBackend, SystemBackend};
    if crate::core::elevation::is_elevated() {
        return RealBackend.default_ledger_path().parent().map(|d| d.join("logs"));
    }
    crate::core::process::known_local_app_data_dir().map(|d| d.join("WinBlast0").join("logs"))
}

/// The newest log lines, oldest first, at most `max_bytes`.
fn recent_log(dir: &Path, max_bytes: usize) -> String {
    let mut text: String = [OLDER[1], OLDER[0], FILE]
        .iter()
        .filter_map(|name| std::fs::read(dir.join(name)).ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .collect();
    let mut from = text.len().saturating_sub(max_bytes);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    // Start at a whole line.
    if from > 0 {
        from = text[from..].find('\n').map_or(text.len(), |n| from + n + 1);
    }
    text.split_off(from)
}

/// Replace every `needle` (ASCII letters in any case) in `text`.
fn replace_any_case(text: &str, needle: &str, with: &str) -> String {
    if needle.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        match rest.get(..needle.len()) {
            Some(head) if head.eq_ignore_ascii_case(needle) => {
                out.push_str(with);
                rest = &rest[needle.len()..];
            }
            _ => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

/// Replace what follows `marker`, as long as `part` accepts the characters.
fn replace_after(text: &str, marker: &str, with: &str, part: impl Fn(char) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if rest.get(..marker.len()).is_some_and(|head| head.eq_ignore_ascii_case(marker)) {
            out.push_str(&rest[..marker.len()]);
            let tail = &rest[marker.len()..];
            let end = tail.find(|c| !part(c)).unwrap_or(tail.len());
            if end > 0 {
                out.push_str(with);
            }
            rest = &tail[end..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// Take out names: the account, the PC, every `C:\Users\<name>` folder and account numbers.
pub fn redact(text: &str, user: &str, pc: &str) -> String {
    // Quoted paths in the log have doubled backslashes.
    let text = &text.replace("\\\\", "\\");
    let in_name = |c: char| !matches!(c, '\\' | '/' | '"' | '\'' | '\n' | '\r' | '|' | '<' | '>' | ':' | '*' | '?');
    let mut out = replace_after(text, "\\Users\\", "<user>", in_name);
    out = replace_after(&out, "/Users/", "<user>", in_name);
    out = replace_after(&out, "S-1-5-21-", "<account>", |c| c.is_ascii_digit() || c == '-');
    out = replace_after(&out, "S-1-12-1-", "<account>", |c| c.is_ascii_digit() || c == '-');
    // Very short names would blank ordinary words; in paths they are gone already.
    for (name, with) in [(user, "<user>"), (pc, "<pc>")] {
        if name.chars().count() >= 3 {
            out = replace_any_case(&out, name, with);
        }
    }
    out
}

fn account_and_pc() -> (String, String) {
    use windows::Win32::System::SystemInformation::{ComputerNamePhysicalNetBIOS, GetComputerNameExW};
    use windows::Win32::System::WindowsProgramming::GetUserNameW;
    let text = |name: &[u16], len: usize| String::from_utf16_lossy(name.get(..len).unwrap_or_default());
    let mut name = [0u16; 257];
    let mut len = name.len() as u32;
    // SAFETY: the call gets the buffer with its length; `len` then counts the final zero too.
    let got = unsafe { GetUserNameW(Some(windows::core::PWSTR(name.as_mut_ptr())), &mut len) }.is_ok();
    let user = if got { text(&name, (len as usize).saturating_sub(1)) } else { String::new() };
    let mut len = name.len() as u32;
    let buffer = Some(windows::core::PWSTR(name.as_mut_ptr()));
    // SAFETY: as above, without the final zero.
    let got = unsafe { GetComputerNameExW(ComputerNamePhysicalNetBIOS, buffer, &mut len) }.is_ok();
    let pc = if got { text(&name, len as usize) } else { String::new() };
    (user, pc)
}

/// Write the diagnostics file (facts given by the caller, then the recent log) into a new file
/// on the desktop and return its path.
pub fn export(facts: &str) -> Result<PathBuf, String> {
    let desktop = crate::core::process::known_desktop_dir().ok_or("the desktop folder could not be located")?;
    export_to(&desktop, facts, log_dir().as_deref())
}

fn export_to(folder: &Path, facts: &str, logs: Option<&Path>) -> Result<PathBuf, String> {
    let log = logs.map(|d| recent_log(d, 512 * 1024)).unwrap_or_default();
    let (user, pc) = account_and_pc();
    let text = format!(
        "WinBlast0 diagnostics. Names of the user, the PC and accounts were taken out.\n\n{facts}\n\n--- log ---\n{}",
        if log.is_empty() { "(no log)\n" } else { &log }
    );
    let path = folder.join(format!("WinBlast0-diagnostics-{}.txt", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    // A new file only: never through a link or over something that is there.
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut f| f.write_all(redact(&text, &user, &pc).as_bytes()))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wb0-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn names_are_taken_out() {
        let text = "C:\\Users\\Ayşe Öz\\AppData\\x c:\\users\\bob\\y ANNA on DESKTOP-1 and anna's \
                    \"C:/Users/Ayşe Öz/z\" task S-1-5-21-11-22-33-1001 of S-1-5-18";
        let out = redact(text, "Anna", "desktop-1");
        assert_eq!(
            out,
            "C:\\Users\\<user>\\AppData\\x c:\\users\\<user>\\y <user> on <pc> and <user>'s \
             \"C:/Users/<user>/z\" task S-1-5-21-<account> of S-1-5-18"
        );
        assert_eq!(redact(r#"open "C:\\Users\\bo\\x.exe" failed"#, "Someone", "pc1"), r#"open "C:\Users\<user>\x.exe" failed"#);
        assert_eq!(redact("an answer", "an", ""), "an answer", "short names blank no words");
        assert_eq!(redact("日本語 ユーザー名 です", "ユーザー名", "x"), "日本語 <user> です");
    }

    #[test]
    fn the_log_keeps_a_limited_size_and_its_newest_lines() {
        let dir = temp("size");
        let mut log = LogFile::open(&dir).unwrap();
        for i in 0..5 {
            log.write(format!("{i} {}\n", "x".repeat(700 * 1024)).as_bytes());
        }
        log.write(b"last line\n");
        drop(log);
        let files = std::fs::read_dir(&dir).unwrap().flatten().collect::<Vec<_>>();
        assert_eq!(files.len(), 3);
        assert!(files.iter().all(|f| f.metadata().unwrap().len() <= MAX_BYTES));
        // A restart goes on in the same file.
        LogFile::open(&dir).unwrap().write(b"after a restart\n");
        assert_eq!(recent_log(&dir, 40), "last line\nafter a restart\n");
        assert_eq!(recent_log(&temp("none"), 40), "");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_diagnostics_file_holds_facts_and_log_without_the_account() {
        let dir = temp("export");
        let (user, pc) = account_and_pc();
        assert!(!user.is_empty() && !pc.is_empty());
        LogFile::open(&dir).unwrap().write(format!("C:\\Users\\{user}\\x on {pc}\n").as_bytes());
        let file = export_to(&dir, &format!("Account: {user}"), Some(&dir)).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("C:\\Users\\<user>\\x on "), "{text}");
        if user.len() >= 3 && pc.len() >= 3 {
            assert!(!text.contains(&user) && !text.contains(&pc), "{text}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
