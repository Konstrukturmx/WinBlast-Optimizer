//! Silent subprocess launcher for WinBlast0.
//!
//! Enforces `CREATE_NO_WINDOW` on Windows for all subprocess invocations, and starts known
//! Windows tools by their full path (F-20): `CreateProcess` searches the exe's own folder and the
//! current directory before System32, so a `powershell.exe` planted next to a portable copy
//! would otherwise run elevated.

use std::ffi::OsStr;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::time::{Duration, Instant};

/// Wrapper constructing [`TimedCommand`]s with stealth execution flags.
pub struct SilentCommand;

impl SilentCommand {
    /// A command for `program` (resolved by [`resolve_program`]) with `CREATE_NO_WINDOW` and a
    /// timeout ([`default_timeout`]); `output()` / `status()` stop the process tree when it
    /// expires (D1 / F-9: one hung PowerShell, DISM or curl call used to freeze its feature).
    #[allow(clippy::new_ret_no_self)]
    pub fn new<S: AsRef<OsStr>>(program: S) -> TimedCommand {
        let (resolved, held) = resolve_held(program.as_ref());
        let name = resolved
            .file_stem()
            .map(|s| s.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let mut cmd = Command::new(&resolved);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: 0x0800_0000
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        TimedCommand { timeout: default_timeout(&name), cmd, program: name, _held: held }
    }
}

/// How long a tool may run before it is stopped.
pub fn default_timeout(program: &str) -> Duration {
    match program {
        "sfc" | "dism" => Duration::from_secs(3 * 3600),
        "winget" | "choco" => Duration::from_secs(3600),
        "powershell" | "curl" | "pnputil" => Duration::from_secs(30 * 60),
        _ => Duration::from_secs(10 * 60),
    }
}

/// A `Command` whose `output()` and `status()` give up after a timeout.
pub struct TimedCommand {
    cmd: Command,
    timeout: Duration,
    program: String,
    /// Keeps a checked program link from being replaced before it was started.
    _held: Option<std::fs::File>,
}

impl TimedCommand {
    pub fn arg<S: AsRef<OsStr>>(&mut self, arg: S) -> &mut Self {
        self.cmd.arg(arg);
        self
    }

    pub fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.cmd.args(args);
        self
    }

    pub fn env<K: AsRef<OsStr>, V: AsRef<OsStr>>(&mut self, key: K, val: V) -> &mut Self {
        self.cmd.env(key, val);
        self
    }

    pub fn current_dir<P: AsRef<std::path::Path>>(&mut self, dir: P) -> &mut Self {
        self.cmd.current_dir(dir);
        self
    }

    /// Override the timeout for this call (e.g. short probes on the monitor thread).
    pub fn timeout(&mut self, timeout: Duration) -> &mut Self {
        self.timeout = timeout;
        self
    }

    /// Start without waiting (the caller owns the child; no timeout applies).
    pub fn spawn(&mut self) -> std::io::Result<Child> {
        self.cmd.spawn()
    }

    /// Run to completion, capturing stdout/stderr, or stop it after the timeout.
    pub fn output(&mut self) -> std::io::Result<Output> {
        self.cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = self.cmd.spawn()?;
        let out = PipeReader::start(child.stdout.take());
        let err = PipeReader::start(child.stderr.take());
        let status = self.wait_or_kill(&mut child)?;
        Ok(Output { status, stdout: out.finish(), stderr: err.finish() })
    }

    /// Run to completion without capturing output, or stop it after the timeout.
    pub fn status(&mut self) -> std::io::Result<ExitStatus> {
        self.cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = self.cmd.spawn()?;
        self.wait_or_kill(&mut child)
    }

    fn wait_or_kill(&self, child: &mut Child) -> std::io::Result<ExitStatus> {
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            if start.elapsed() >= self.timeout {
                kill_process_tree(child.id());
                let _ = child.kill();
                let _ = child.wait();
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    format!(
                        "{} did not finish within {} s and was stopped",
                        self.program,
                        self.timeout.as_secs()
                    ),
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Stop a process and everything it started (`taskkill /T /F`), e.g. PowerShell's children.
pub fn kill_process_tree(pid: u32) {
    let mut cmd = Command::new(system32_dir().join("taskkill.exe"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Windows tools that live directly in System32.
const SYSTEM32_TOOLS: &[&str] = &[
    "bcdedit", "certutil", "cleanmgr", "cmd", "curl", "dism", "fsutil", "icacls", "ipconfig", "net",
    "netsh", "pnputil", "powercfg", "reg", "rundll32", "sc", "schtasks", "sfc", "shutdown",
    "taskkill", "tasklist", "wevtutil", "where", "whoami", "wmic", "w32tm", "manage-bde",
];

/// The System32 folder from `GetSystemDirectoryW` (not from environment variables, which a
/// user can change).
pub fn system32_dir() -> PathBuf {
    #[cfg(windows)]
    {
        let mut buf = [0u16; 260];
        let n = unsafe { windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut buf)) } as usize;
        if n > 0 && n < buf.len() {
            return PathBuf::from(String::from_utf16_lossy(&buf[..n]));
        }
    }
    PathBuf::from(r"C:\Windows\System32")
}

#[cfg(windows)]
fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};
    let p = unsafe { SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None) }.ok()?;
    let s = unsafe { p.to_string() }.ok();
    unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _)) };
    s.map(PathBuf::from)
}

/// `%LOCALAPPDATA%` of the account this process runs as.
pub fn known_local_app_data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        known_folder(&windows::Win32::UI::Shell::FOLDERID_LocalAppData)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// `%ProgramData%` from the shell's known-folder API.
pub fn known_program_data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        known_folder(&windows::Win32::UI::Shell::FOLDERID_ProgramData)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// The desktop folder of the account this process runs as.
pub fn known_desktop_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        known_folder(&windows::Win32::UI::Shell::FOLDERID_Desktop)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// `C:\Program Files` from the shell's known-folder API.
pub fn known_program_files_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        known_folder(&windows::Win32::UI::Shell::FOLDERID_ProgramFiles)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// The Start menu's program folder for all users
/// (`C:\ProgramData\Microsoft\Windows\Start Menu\Programs`).
pub fn known_common_programs_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        known_folder(&windows::Win32::UI::Shell::FOLDERID_CommonPrograms)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Open an `https://` link in the user's default browser **without** admin rights (B7).
/// `rundll32 url.dll` from this elevated process would start the browser elevated; handing the
/// link to `explorer.exe` lets the already-running, non-elevated shell open it.
pub fn open_url_unelevated(url: &str) -> std::io::Result<()> {
    if !url.starts_with("https://") || url.contains(['"', ' ', '\n', '\r']) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "only plain https links are opened"));
    }
    hand_to_explorer(url)
}

fn hand_to_explorer(target: &str) -> std::io::Result<()> {
    let explorer = system32_dir()
        .parent()
        .map(|w| w.join("explorer.exe"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\explorer.exe"));
    Command::new(explorer).arg(target).spawn().map(|_| ())
}

/// Windows' own pages that may be opened from the app.
pub const WINDOWS_PAGES: &[&str] = &["windowsdefender://appbrowser"];

/// Open one of [`WINDOWS_PAGES`] through the non-elevated shell.
pub fn open_windows_page(page: &str) -> std::io::Result<()> {
    if !WINDOWS_PAGES.contains(&page) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "unknown Windows page"));
    }
    hand_to_explorer(page)
}

/// Collects a pipe on its own thread. A program can leave a child behind that keeps the pipe open,
/// so the end is waited for only for a limited time after the program itself ended.
struct PipeReader {
    data: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    done: std::sync::mpsc::Receiver<()>,
}

impl PipeReader {
    const GRACE: Duration = Duration::from_secs(5);

    fn start<R: Read + Send + 'static>(pipe: Option<R>) -> Self {
        let data = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (tx, done) = std::sync::mpsc::channel();
        let shared = std::sync::Arc::clone(&data);
        std::thread::spawn(move || {
            if let Some(mut pipe) = pipe {
                let mut buf = [0u8; 16 * 1024];
                while let Ok(n) = pipe.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    shared.lock().unwrap_or_else(|p| p.into_inner()).extend_from_slice(&buf[..n]);
                }
            }
            let _ = tx.send(());
        });
        Self { data, done }
    }

    fn finish(self) -> Vec<u8> {
        let _ = self.done.recv_timeout(Self::GRACE);
        std::mem::take(&mut *self.data.lock().unwrap_or_else(|p| p.into_inner()))
    }
}

/// [`resolve_program`], with the handle that keeps a checked link unchanged.
fn resolve_held(program: &OsStr) -> (PathBuf, Option<std::fs::File>) {
    #[cfg(windows)]
    if matches!(program.to_string_lossy().to_ascii_lowercase().as_str(), "winget" | "winget.exe") {
        return match winget_alias() {
            Some((path, link)) => (path, Some(link)),
            None => (blocked("winget"), None),
        };
    }
    (resolve_program(program), None)
}

/// Full path for a bare tool name. Paths (anything with a separator) and unknown names are
/// returned unchanged.
pub fn resolve_program(program: &OsStr) -> PathBuf {
    let s = program.to_string_lossy();
    if s.contains(['\\', '/']) {
        return PathBuf::from(program);
    }
    let lower = s.to_ascii_lowercase();
    let base = lower.strip_suffix(".exe").unwrap_or(&lower);
    let sys = system32_dir();
    if SYSTEM32_TOOLS.contains(&base) {
        return sys.join(format!("{base}.exe"));
    }
    match base {
        "powershell" => sys.join("WindowsPowerShell").join("v1.0").join("powershell.exe"),
        "nvidia-smi" => {
            let in_sys = sys.join("nvidia-smi.exe");
            if in_sys.is_file() {
                in_sys
            } else {
                PathBuf::from(r"C:\Program Files\NVIDIA Corporation\NVSMI\nvidia-smi.exe")
            }
        }
        #[cfg(windows)]
        "winget" => winget_alias().map_or_else(|| blocked(base), |(path, _)| path),
        #[cfg(windows)]
        "choco" => known_program_data_dir()
            .map(|d| d.join("chocolatey").join("bin").join("choco.exe"))
            // ProgramData is open to every user: only an administrator's Chocolatey is run.
            .filter(|p| crate::trust::is_protected_program(p))
            .unwrap_or_else(|| blocked(base)),
        _ => PathBuf::from(program),
    }
}

/// A path that does not exist, for a tool that must not be started: the bare name would make
/// Windows search folders that other programs can write to.
fn blocked(tool: &str) -> PathBuf {
    system32_dir().join(format!("{tool}-not-trusted")).join(format!("{tool}.exe"))
}

/// WinGet's start link in the user's own folder, once it is proven to lead to the WinGet that
/// Windows installed (a folder only the system can write to). Other programs could replace the
/// link, so the open handle that comes with it keeps it as it is until WinGet was started.
#[cfg(windows)]
fn winget_alias() -> Option<(PathBuf, std::fs::File)> {
    let path = known_local_app_data_dir()?.join("Microsoft").join("WindowsApps").join("winget.exe");
    let link = open_link(&path)?;
    let parts = app_link_parts(&read_reparse(&link)?)?;
    let target = std::path::Path::new(&parts[2]);
    // Elevated, the whole way up can be checked; without admin rights Windows' package register
    // vouches for the `WindowsApps` folder (see `is_package_program`).
    let trusted = is_winget_link(&parts)
        && (crate::trust::is_protected_program(target) || crate::trust::is_package_program(target, &parts[0]));
    if !trusted {
        tracing::warn!("winget.exe does not lead to the installed WinGet; not started");
    }
    // By its real path: a folder on the way could be a junction that is turned elsewhere in the
    // meantime, but the real folders cannot be moved while the link in them is open.
    trusted.then(|| Some((final_path(&link)?, link))).flatten()
}

/// Where an open file really is, without links and junctions.
#[cfg(windows)]
fn final_path(file: &std::fs::File) -> Option<PathBuf> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{GetFinalPathNameByHandleW, FILE_NAME_NORMALIZED};
    let mut buf = vec![0u16; 1024];
    // SAFETY: the handle is open and the buffer carries its length.
    let n = unsafe { GetFinalPathNameByHandleW(HANDLE(file.as_raw_handle()), &mut buf, FILE_NAME_NORMALIZED) } as usize;
    let path = String::from_utf16(buf.get(..n).filter(|p| !p.is_empty())?).ok()?;
    Some(PathBuf::from(crate::updater::clean_exe_path(&path)))
}

/// The link itself (not what it leads to), kept from being changed, replaced or removed.
#[cfg(windows)]
fn open_link(path: &std::path::Path) -> Option<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .ok()
}

#[cfg(windows)]
fn read_reparse(file: &std::fs::File) -> Option<Vec<u8>> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Ioctl::FSCTL_GET_REPARSE_POINT;
    use windows::Win32::System::IO::DeviceIoControl;
    let mut buf = vec![0u8; 16 * 1024];
    let mut len = 0u32;
    // SAFETY: the handle is open for the call and the buffer has the size passed along.
    unsafe {
        DeviceIoControl(
            HANDLE(file.as_raw_handle()),
            FSCTL_GET_REPARSE_POINT,
            None,
            0,
            Some(buf.as_mut_ptr().cast()),
            buf.len() as u32,
            Some(&mut len),
            None,
        )
    }
    .ok()?;
    buf.truncate(len as usize);
    Some(buf)
}

/// Texts of an app execution link: package family, app id, program file, kind.
fn app_link_parts(data: &[u8]) -> Option<Vec<String>> {
    const IO_REPARSE_TAG_APPEXECLINK: u32 = 0x8000_001B;
    // Tag (4), length (2), reserved (2), version (4), then UTF-16 texts that end with a zero.
    let tag = u32::from_le_bytes(data.get(..4)?.try_into().ok()?);
    if tag != IO_REPARSE_TAG_APPEXECLINK {
        return None;
    }
    let wide: Vec<u16> = data.get(12..)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    let parts: Vec<String> =
        wide.split(|&c| c == 0).map(String::from_utf16_lossy).take(4).collect();
    (parts.len() >= 3 && parts[..3].iter().all(|p| !p.is_empty())).then_some(parts)
}

/// Does the link name Microsoft's WinGet package and a program below `Program Files\WindowsApps`?
fn is_winget_link(parts: &[String]) -> bool {
    const FAMILY: &str = "Microsoft.DesktopAppInstaller_8wekyb3d8bbwe";
    let Some(apps) = known_program_files_dir().map(|d| d.join("WindowsApps")) else { return false };
    let target = std::path::Path::new(&parts[2]);
    let plain = target.components().all(|c| c != std::path::Component::ParentDir);
    parts[0].eq_ignore_ascii_case(FAMILY)
        && plain
        && target.starts_with(apps)
        && target.file_name().is_some_and(|n| n.eq_ignore_ascii_case("winget.exe"))
}

/// Decode raw console output bytes using Windows active OEM codepage (`CP_OEMCP = 1`)
/// FIRST when `GetOEMCP() != 65001`, falling back to UTF-8 so localized status strings
/// never corrupt or suffer multi-byte CP850/CP1251 UTF-8 collisions.
pub fn decode_oem_bytes(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::{
            GetOEMCP, MultiByteToWideChar, CP_OEMCP, MB_PRECOMPOSED,
        };
        unsafe {
            if GetOEMCP() != 65001 {
                let needed = MultiByteToWideChar(CP_OEMCP, MB_PRECOMPOSED, bytes, None);
                if needed > 0 {
                    let mut wide = vec![0u16; needed as usize];
                    let written =
                        MultiByteToWideChar(CP_OEMCP, MB_PRECOMPOSED, bytes, Some(&mut wide));
                    if written > 0 {
                        return String::from_utf16_lossy(&wide[..written as usize]);
                    }
                }
            }
        }
    }
    if let Ok(utf8) = std::str::from_utf8(bytes) {
        return utf8.to_string();
    }
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_link(texts: &[&str]) -> Vec<u8> {
        let mut data = 0x8000_001Bu32.to_le_bytes().to_vec();
        data.extend([0; 4]);
        data.extend(3u32.to_le_bytes());
        for t in texts {
            data.extend(t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        }
        data
    }

    #[test]
    fn only_the_installed_winget_is_started() {
        const FAMILY: &str = "Microsoft.DesktopAppInstaller_8wekyb3d8bbwe";
        let apps = known_program_files_dir().unwrap().join("WindowsApps");
        let good = apps.join("Microsoft.DesktopAppInstaller_1.2.3.0_x64__8wekyb3d8bbwe").join("winget.exe");
        let check = |family: &str, target: &str| {
            app_link_parts(&app_link(&[family, "x!winget", target, "0"])).is_some_and(|p| is_winget_link(&p))
        };
        assert!(check(FAMILY, good.to_str().unwrap()));
        assert!(!check("Other.App_8wekyb3d8bbwe", good.to_str().unwrap()), "another package");
        assert!(!check(FAMILY, r"C:\Users\me\winget.exe"));
        assert!(!check(FAMILY, apps.join("..").join("evil").join("winget.exe").to_str().unwrap()));
        assert!(!check(FAMILY, apps.join("x").join("evil.exe").to_str().unwrap()));
        assert!(app_link_parts(b"MZ an ordinary program").is_none(), "not a link");
        assert!(app_link_parts(&[]).is_none());
        assert!(!blocked("winget").exists(), "a refused tool is never found");
        // This PC's own WinGet, where there is one. Store apps need a desktop, which a remote
        // session (the VM tests) does not have.
        let desktop = crate::elevation::is_session_user().is_some();
        if desktop && known_local_app_data_dir().unwrap().join(r"Microsoft\WindowsApps\winget.exe").symlink_metadata().is_ok() {
            let out = SilentCommand::new("winget").arg("--version").output().expect("starts while the link is held");
            assert!(out.status.success() && out.stdout.starts_with(b"v"), "{out:?}");
        }
    }

    #[test]
    fn a_held_link_is_started_where_it_really_is() {
        let base = std::env::temp_dir().join(format!("wb0-held-{}", std::process::id()));
        let (real, way) = (base.join("real"), base.join("way"));
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(real.join("tool.exe"), b"x").unwrap();
        let made = Command::new(system32_dir().join("cmd.exe")).args(["/c", "mklink", "/J"]).arg(&way).arg(&real).output().unwrap();
        assert!(made.status.success());
        let held = open_link(&way.join("tool.exe")).unwrap();
        let path = final_path(&held).unwrap();
        assert!(path.ends_with(r"real\tool.exe"), "{}", path.display());
        // Nothing in the real path can be exchanged while it is held.
        assert!(std::fs::rename(&real, base.join("gone")).is_err());
        assert!(std::fs::remove_file(real.join("tool.exe")).is_err());
        assert!(std::fs::write(real.join("tool.exe"), b"y").is_err());
        drop(held);
        std::fs::remove_dir(&way).unwrap();
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn system_tools_resolve_to_system32() {
        let sys = system32_dir();
        assert!(sys.join("kernel32.dll").is_file(), "{} is not System32", sys.display());
        for tool in ["sc", "schtasks.exe", "PowerShell", "curl.exe", "icacls"] {
            let p = resolve_program(OsStr::new(tool));
            assert!(p.is_absolute(), "{tool} -> {}", p.display());
            assert!(p.starts_with(&sys), "{tool} -> {}", p.display());
            assert!(p.is_file(), "{tool} -> {} does not exist", p.display());
        }
    }

    #[test]
    fn hung_command_is_stopped_after_its_timeout() {
        let start = Instant::now();
        let res = SilentCommand::new("powershell")
            .args(["-NoProfile", "-Command", "Start-Sleep -Seconds 30"])
            .timeout(Duration::from_secs(2))
            .output();
        let err = res.expect_err("must time out");
        assert_eq!(err.kind(), std::io::ErrorKind::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(15), "took {:?}", start.elapsed());
    }

    #[test]
    fn output_is_captured() {
        let out = SilentCommand::new("cmd").args(["/c", "echo hello"]).output().expect("cmd");
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("hello"));
    }

    #[test]
    fn paths_and_unknown_names_are_unchanged() {
        assert_eq!(resolve_program(OsStr::new(r"C:\x\y.exe")), PathBuf::from(r"C:\x\y.exe"));
        assert_eq!(resolve_program(OsStr::new("my-tool")), PathBuf::from("my-tool"));
    }
}
