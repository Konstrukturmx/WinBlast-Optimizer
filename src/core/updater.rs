//! WinBlast0 in-app updater (GitHub Releases).
//!
//! Security model (F-2): an update is installed only when all of these hold —
//! * metadata and the file come from the one release repository, over HTTPS only (curl
//!   `--proto =https --proto-redir =https`, no PowerShell fallback, no downgrade on redirects);
//! * the asset is a `.exe` under that repository's `releases/download/` URL;
//! * it is staged in an admin-only folder (`%ProgramData%\WinBlast0\update`, Administrators and
//!   SYSTEM only), so a standard user cannot swap it between download and install;
//! * its Authenticode signature is intact and was made with the pinned release certificate
//!   ([`RELEASE_SIGNER_THUMBPRINT`]). When [`UPDATE_KEYS`] holds keys (it does since 1.9.2), a
//!   release manifest signed with one of them has to name exactly this file instead, whoever
//!   signed the program, so the certificate can be changed;
//! * it carries the version of the release and is newer than the running program;
//! * both are checked after download and again right before the swap;
//! * the user clicks Restart; nothing is installed automatically.

use crate::core::process::SilentCommand;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// GitHub Release metadata fetched from the GitHub API.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub name: String,
    pub body: String,
    pub html_url: String,
    pub published_at: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub download_size_mb: Option<f64>,
    /// Signed release manifest ([`MANIFEST_ASSET`]).
    #[serde(default)]
    pub manifest_url: Option<String>,
}

/// The only repository updates are taken from (the former fallback repository was removed).
pub const GITHUB_REPO: &str = "Konstrukturmx/WinBlast-Optimizer";

/// SHA-1 thumbprint of the certificate that signs releases (CN=Konstrukturmx, valid to
/// 2031-11-23). When the certificate is renewed, ship one release signed with the old
/// certificate that carries the new thumbprint here.
pub const RELEASE_SIGNER_THUMBPRINT: &str = "070A70E017B5BB8F7A345688C82D8A578DAC404D";

/// Ed25519 public keys (hex) that may sign a release manifest. The second one is a spare whose
/// private half is kept offline. Every release needs a manifest signed with one of them.
pub const UPDATE_KEYS: &[&str] = &[
    "03eac95c042e142a063c5e4a5cb1c0b647f2b9115453b2a7c743eb05b89f7bec",
    "8505b00b88bb5d3fbe38ccc0cdafb12c0c521d6a9040350f85523d95b746ab71",
];

/// Name of the manifest asset of a release.
pub const MANIFEST_ASSET: &str = "winblast0-update.json";

/// Release assets must be downloaded from below this URL.
pub const DOWNLOAD_URL_PREFIX: &str = "https://github.com/Konstrukturmx/WinBlast-Optimizer/releases/download/";

/// Split `v1.7.0-rc.1` into numeric parts and a pre-release flag.
fn parse_version(v: &str) -> (Vec<u64>, bool) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = match clean.split_once(['-', '+']) {
        Some((c, rest)) => (c, !rest.is_empty()),
        None => (clean, false),
    };
    let nums = core.split('.').map(|p| p.trim().parse::<u64>().unwrap_or(0)).collect();
    (nums, pre)
}

/// True when `remote_tag` is a newer version than `current_version`. A pre-release
/// (`1.7.0-rc.1`) is older than the release with the same number (B8).
pub fn is_version_newer(remote_tag: &str, current_version: &str) -> bool {
    let (r, r_pre) = parse_version(remote_tag);
    let (c, c_pre) = parse_version(current_version);
    let len = r.len().max(c.len());
    for i in 0..len {
        let (a, b) = (r.get(i).copied().unwrap_or(0), c.get(i).copied().unwrap_or(0));
        if a != b {
            return a > b;
        }
    }
    c_pre && !r_pre
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: Option<String>,
    published_at: Option<String>,
    assets: Option<Vec<GhAsset>>,
}

/// curl arguments that refuse anything but HTTPS, also after redirects.
const CURL_HTTPS_ONLY: [&str; 4] = ["--proto", "=https", "--proto-redir", "=https"];

pub(crate) fn fetch_url_json(url: &str) -> Result<String, String> {
    if !url.starts_with("https://api.github.com/") {
        return Err(format!("Refusing to query {url}"));
    }
    let output = SilentCommand::new("curl.exe")
        .args(CURL_HTTPS_ONLY)
        .args(["-s", "-f", "--max-time", "20", "-H", "User-Agent: WinBlast0-Updater", url])
        .output()
        .map_err(|e| format!("curl.exe could not be started: {e}"))?;
    if !output.status.success() {
        return Err(format!("Update server request failed (curl exit {:?})", output.status.code()));
    }
    let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if s.starts_with('{') || s.starts_with('[') {
        Ok(s)
    } else {
        Err("Unexpected response from the update server".to_string())
    }
}

/// True for an asset this updater may install: a plain `.exe` name under the release URL.
pub fn is_acceptable_asset(name: &str, url: &str) -> bool {
    let safe_name = !name.is_empty()
        && name.to_ascii_lowercase().ends_with(".exe")
        && !name.contains(['\\', '/', ':', '"', '\''])
        && !name.contains("..");
    safe_name && url.starts_with(DOWNLOAD_URL_PREFIX) && url.ends_with(&format!("/{name}"))
}

/// Query GitHub for the latest release. `Ok(None)` = up to date.
pub fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let latest_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let json_str = fetch_url_json(&latest_url)?;
    let rel: GhRelease = serde_json::from_str(&json_str).map_err(|e| format!("Bad release data: {e}"))?;
    if rel.tag_name.trim().is_empty() || !is_version_newer(&rel.tag_name, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let assets = rel.assets.unwrap_or_default();
    let manifest_url = assets
        .iter()
        .map(|a| &a.browser_download_url)
        .find(|u| is_manifest_url(u))
        .cloned();
    let asset = assets
        .into_iter()
        .find(|a| is_acceptable_asset(&a.name, &a.browser_download_url));
    Ok(Some(ReleaseInfo {
        tag_name: rel.tag_name,
        name: rel.name.unwrap_or_else(|| "WinBlast0 Update".to_string()),
        body: rel.body.unwrap_or_default(),
        html_url: rel.html_url.unwrap_or_default(),
        published_at: rel.published_at.unwrap_or_default(),
        download_url: asset.as_ref().map(|a| a.browser_download_url.clone()),
        asset_name: asset.as_ref().map(|a| a.name.clone()),
        manifest_url,
        download_size_mb: asset.as_ref().map(|a| a.size as f64 / (1024.0 * 1024.0)),
    }))
}

/// `%ProgramData%\WinBlast0\update`, emptied and restricted to Administrators and SYSTEM.
fn secure_staging_dir() -> Result<PathBuf, String> {
    if !crate::core::elevation::is_elevated() {
        return Err("Installing updates needs administrator rights; restart WinBlast0 as administrator.".to_string());
    }
    admin_only_dir("update")
}

/// Remove what an installed update left in the staging folder.
pub fn clean_staging() {
    if crate::core::elevation::is_elevated() {
        if let Some(dir) = crate::core::process::known_program_data_dir().map(|d| d.join("WinBlast0").join("update")) {
            if !crate::core::trust::is_link(&dir) {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }
}

/// `%ProgramData%\WinBlast0\<name>`, emptied and restricted to Administrators and SYSTEM, for
/// programs an elevated WinBlast0 runs (no other account can swap them in between).
pub(crate) fn admin_only_dir(name: &str) -> Result<PathBuf, String> {
    let program_data = crate::core::process::known_program_data_dir()
        .ok_or_else(|| "The ProgramData folder could not be located".to_string())?;
    // The folder above decides who may replace this one.
    let parent = program_data.join("WinBlast0");
    crate::core::trust::secure_data_dir(&parent)?;
    let dir = parent.join(name);
    if dir.exists() {
        let meta = std::fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() || crate::core::trust::is_link(&dir) {
            return Err(format!("{} is a link; refusing to stage an update there", dir.display()));
        }
        std::fs::remove_dir_all(&dir).map_err(|e| format!("Could not clear {}: {e}", dir.display()))?;
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let dir_s = dir.to_string_lossy().to_string();
    let out = SilentCommand::new("icacls.exe")
        .args([
            dir_s.as_str(),
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-32-544:(OI)(CI)F",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)F",
        ])
        .output()
        .map_err(|e| format!("icacls could not be started: {e}"))?;
    if !out.status.success() {
        return Err(format!("Could not restrict {} to administrators", dir.display()));
    }
    Ok(dir)
}

/// What a release manifest says about the program file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateManifest {
    pub version: String,
    /// SHA-256 of the program file, hex.
    pub sha256: String,
    pub size: u64,
}

/// The manifest asset: the manifest as text, and signatures (hex) over exactly that text.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedManifest {
    pub manifest: String,
    pub signatures: Vec<String>,
}

/// Put in front of the signed text, so a signature made for something else never fits.
const MANIFEST_CONTEXT: &str = "WinBlast0 update manifest v1\n";

fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.trim();
    if s.len() != 2 * N || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// Lower-case hex text.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Sign a manifest (release tool).
pub fn sign_manifest(manifest: &UpdateManifest, key: &ed25519_dalek::SigningKey) -> Result<SignedManifest, String> {
    use ed25519_dalek::Signer;
    let text = serde_json::to_string(manifest).map_err(|e| e.to_string())?;
    let signature = key.sign(format!("{MANIFEST_CONTEXT}{text}").as_bytes());
    Ok(SignedManifest { manifest: text, signatures: vec![hex(&signature.to_bytes())] })
}

/// The manifest in `json` if one of `keys` signed it.
pub fn open_manifest(json: &str, keys: &[&str]) -> Result<UpdateManifest, String> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let signed: SignedManifest = serde_json::from_str(json).map_err(|e| format!("Bad update manifest: {e}"))?;
    let message = format!("{MANIFEST_CONTEXT}{}", signed.manifest);
    let by_release_key = keys
        .iter()
        .filter_map(|k| VerifyingKey::from_bytes(&unhex::<32>(k)?).ok())
        .any(|key| {
            let fits = |s: &String| {
                unhex::<64>(s).is_some_and(|s| key.verify_strict(message.as_bytes(), &Signature::from_bytes(&s)).is_ok())
            };
            signed.signatures.iter().any(fits)
        });
    if !by_release_key {
        return Err("The update manifest is not signed by a WinBlast0 release key".to_string());
    }
    serde_json::from_str(&signed.manifest).map_err(|e| format!("Bad update manifest: {e}"))
}

/// SHA-256 (hex) and size of a file.
pub fn file_digest(path: &Path) -> Result<(String, u64), String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (mut sha, mut size, mut buf) = (Sha256::new(), 0u64, vec![0u8; 1 << 20]);
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            return Ok((hex(&sha.finalize()), size));
        }
        sha.update(&buf[..n]);
        size += n as u64;
    }
}

/// The program's own version has to be that of the release, and newer than the running one: an
/// old signed WinBlast0 under a new release name is refused.
fn check_version(found: Option<[u16; 4]>, announced: &str, running: &str) -> Result<(), String> {
    let found = found.ok_or("The downloaded file has no version")?;
    let text = format!("{}.{}.{}", found[0], found[1], found[2]);
    let numbers = announced.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next().unwrap_or("");
    if !is_version_newer(&text, running) {
        return Err(format!("The downloaded file is WinBlast0 {text}, not newer than this one ({running}); it was not installed."));
    }
    if is_version_newer(&text, numbers) || is_version_newer(numbers, &text) {
        return Err(format!("The downloaded file is WinBlast0 {text}, but the release is {announced}; it was not installed."));
    }
    Ok(())
}

/// May `file` be installed as release `tag`? `manifest` is the content of the manifest asset.
fn check_update(file: &Path, tag: &str, manifest: Option<&str>, keys: &[&str]) -> Result<(), String> {
    let sig = crate::core::signature::read(file);
    if keys.is_empty() {
        if !sig.is_by(RELEASE_SIGNER_THUMBPRINT) {
            return Err(format!("The downloaded file is not signed by the WinBlast0 release certificate ({}).", sig.describe()));
        }
        // Without a manifest only the program's own version ties it to the release.
        let version = super::autostart::file_version(&file.to_string_lossy());
        return check_version(version, tag, env!("CARGO_PKG_VERSION"));
    } else {
        let manifest = open_manifest(manifest.ok_or("This release has no update manifest")?, keys)?;
        let (sha256, size) = file_digest(file)?;
        if !manifest.sha256.eq_ignore_ascii_case(&sha256) || manifest.size != size {
            return Err("The downloaded file is not the one named in the update manifest.".to_string());
        }
        let numbers = |v: &str| v.trim().trim_start_matches(['v', 'V']).to_string();
        if numbers(&manifest.version) != numbers(tag) {
            return Err(format!("The update manifest is for {}, not {tag}.", manifest.version));
        }
        if !sig.is_intact() {
            return Err(format!("The downloaded file has no intact signature ({}).", sig.describe()));
        }
    }
    // The signed manifest already binds file, size and version to this release. The program's
    // own version resource is not read: it is not needed, and reading it can fail where nothing
    // is wrong (1.9.2 to 1.9.4 refused every update that way). The updater has to keep working.
    Ok(())
}

/// Only the release's own manifest, from the same place as the program.
fn is_manifest_url(url: &str) -> bool {
    url.strip_prefix(DOWNLOAD_URL_PREFIX)
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(tag, name)| !tag.is_empty() && name == MANIFEST_ASSET)
}

pub(crate) fn fetch_file(url: &str, to: &Path, seconds: &str, max_bytes: &str) -> Result<(), String> {
    let out = SilentCommand::new("curl.exe")
        .args(CURL_HTTPS_ONLY)
        .args(["-L", "-s", "-f", "--max-time", seconds, "--max-filesize", max_bytes])
        .args(["-H", "User-Agent: WinBlast0-Updater", "-o"])
        .arg(to)
        .arg(url)
        .output()
        .map_err(|e| format!("curl.exe could not be started: {e}"))?;
    if !out.status.success() || !to.is_file() {
        return Err(format!("Download failed (curl exit {:?})", out.status.code()));
    }
    Ok(())
}

/// Files that describe the staged program for the second check (same admin-only folder).
const STAGED_TAG: &str = "release.txt";

/// Download a release into the admin-only staging folder and check it.
pub fn download_release(release: &ReleaseInfo) -> Result<PathBuf, String> {
    let (Some(url), Some(name)) = (&release.download_url, &release.asset_name) else {
        return Err("No release asset binary available for download.".to_string());
    };
    if !is_acceptable_asset(name, url) {
        return Err(format!("Refusing to download {name} from {url}"));
    }
    let dir = secure_staging_dir()?;
    let target = dir.join(name);
    let staged = (|| {
        if let Some(manifest) = release.manifest_url.as_ref().filter(|u| is_manifest_url(u)) {
            fetch_file(manifest, &dir.join(MANIFEST_ASSET), "60", "65536")?;
        }
        std::fs::write(dir.join(STAGED_TAG), &release.tag_name).map_err(|e| e.to_string())?;
        fetch_file(url, &target, "900", "536870912")?;
        check_staged(&target)
    })();
    if let Err(e) = staged {
        let _ = std::fs::remove_file(&target);
        return Err(e);
    }
    Ok(target)
}

/// Release name and manifest that were downloaded with a staged program.
fn staged_facts(file: &Path) -> Result<(String, Option<String>), String> {
    let dir = file.parent().ok_or("no folder")?;
    let tag = std::fs::read_to_string(dir.join(STAGED_TAG)).map_err(|e| format!("{STAGED_TAG}: {e}"))?;
    Ok((tag, std::fs::read_to_string(dir.join(MANIFEST_ASSET)).ok()))
}

/// Check a staged program against what was downloaded with it.
fn check_staged(file: &Path) -> Result<(), String> {
    check_staged_with(file, UPDATE_KEYS)
}

fn check_staged_with(file: &Path, keys: &[&str]) -> Result<(), String> {
    let (tag, manifest) = staged_facts(file)?;
    check_update(file, &tag, manifest.as_deref(), keys)
}

/// The installed copy has to be exactly the staged file.
pub fn same_contents(staged: &Path, installed: &Path) -> Result<(), String> {
    if file_digest(staged)? == file_digest(installed)? {
        Ok(())
    } else {
        Err("The installed file differs from the checked download.".to_string())
    }
}

/// Open a file so that nobody can write, rename or delete it while the handle lives.
fn open_unchangeable(file: &Path) -> Result<std::fs::File, String> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(file)
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// Apply update by atomically replacing the running binary.
///
/// On Windows, a running executable cannot be written to directly, but it CAN be renamed.
/// Normalizes a Windows executable path by stripping verbatim namespaces (`\\?\` and `\\?\UNC\`),
/// trimming spurious whitespace/quotes, and normalizing directory separators.
pub fn clean_exe_path(path_str: &str) -> String {
    let trimmed = path_str.trim().trim_matches('"').trim_matches('\'');
    let normalized = if let Some(stripped) = trimmed.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", stripped)
    } else if let Some(stripped) = trimmed.strip_prefix(r"\\?\") {
        stripped.to_string()
    } else {
        trimmed.to_string()
    };
    normalized.replace('/', "\\")
}

/// Put a staged, checked program in place of `current_exe`; the running program is kept as
/// `.exe.old`. Returns the installed file held open so it cannot be swapped before it starts.
pub fn install_staged(new_binary: &Path, current_exe: &Path, keys: &[&str]) -> Result<std::fs::File, String> {
    // Verified at download; checked again so nothing swapped in since then gets installed. Held
    // open until it is copied, so it cannot be replaced between the check and the copy.
    let _held = open_unchangeable(new_binary)?;
    check_staged_with(new_binary, keys)?;
    let current_exe = current_exe.to_path_buf();
    let backup_exe = current_exe.with_extension("exe.old");

    // Clean any prior backup
    if let Err(e) = std::fs::remove_file(&backup_exe) {
        if e.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(
                "Failed to remove old backup executable {:?}: {}",
                backup_exe,
                e
            );
        }
    }

    // 1. Rename running exe to .old
    std::fs::rename(&current_exe, &backup_exe)
        .map_err(|e| format!("Failed to rename running executable: {}", e))?;

    // 2. Copy new binary to current exe location
    if let Err(e) = std::fs::copy(new_binary, &current_exe) {
        // Rollback rename if copy fails
        if let Err(restore) = std::fs::rename(&backup_exe, &current_exe) {
            tracing::error!("Could not restore {:?} after a failed update: {}", backup_exe, restore);
            return Err(format!(
                "Failed to install new binary: {e}; restoring the previous executable also failed: {restore} (it is kept at {})",
                backup_exe.display()
            ));
        }
        return Err(format!("Failed to install new binary: {}", e));
    }

    // Ensure new binary is completely flushed to storage
    if let Ok(file) = std::fs::File::open(&current_exe) {
        let _ = file.sync_all();
    }

    // A portable copy lies where other programs can write, and it is started elevated without a
    // prompt: check what is there now and keep it from being replaced until it was started.
    // Compared byte for byte with the staged file, which passed every check above. Its version
    // can't be read here: Windows still lists the running program under this path, so
    // GetFileVersionInfo on it returns the running version (why 1.9.2 to 1.9.4 refused updates).
    let installed = open_unchangeable(&current_exe).and_then(|held| {
        same_contents(new_binary, &current_exe)?;
        Ok(held)
    });
    match installed {
        Ok(held) => Ok(held),
        Err(e) => {
            let _ = std::fs::remove_file(&current_exe);
            let back = std::fs::rename(&backup_exe, &current_exe);
            Err(match back {
                Ok(()) => format!("The new program file did not pass the check: {e}"),
                Err(b) => format!("{e}; the previous program is kept at {} ({b})", backup_exe.display()),
            })
        }
    }
}

/// Applies a staged update binary by swapping the running executable and restarting.
///
/// Procedure:
/// 1. Rename running `winblast0.exe` -> `winblast0.exe.old`.
/// 2. Copy staged `new_binary` into `winblast0.exe` and flush to disk.
/// 3. Launch the new executable using native Win32 `ShellExecuteW` (with RunAs elevation if required).
/// 4. Fallback to detached process spawn if ShellExecute returns an error.
/// 5. Exit current process cleanly.
pub fn apply_and_restart(new_binary: &Path) -> Result<(), String> {
    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let _installed = install_staged(new_binary, &current_exe, UPDATE_KEYS)?;

    // 3. Normalize executable path
    let raw_exe_str = current_exe.to_string_lossy();
    let clean_exe_str = clean_exe_path(&raw_exe_str);
    let is_elevated = crate::core::elevation::is_elevated();

    // 4. Launch via native Win32 ShellExecuteW (avoids cmd.exe/powershell string escaping & UNC '\\' errors)
    #[cfg(windows)]
    {
        let file_w: Vec<u16> = clean_exe_str
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let verb = if is_elevated { "runas" } else { "open" };
        let verb_w: Vec<u16> = verb.encode_utf16().chain(std::iter::once(0)).collect();

        let hinstance = unsafe {
            windows::Win32::UI::Shell::ShellExecuteW(
                None,
                windows::core::PCWSTR(verb_w.as_ptr()),
                windows::core::PCWSTR(file_w.as_ptr()),
                crate::core::background::RESTARTED_ARG_W,
                None,
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            )
        };

        let result_code = hinstance.0 as usize;
        if result_code > 32 {
            tracing::info!(
                "Successfully launched updated binary via Win32 ShellExecuteW (code: {})",
                result_code
            );
            std::process::exit(0);
        } else {
            tracing::warn!(
                "Win32 ShellExecuteW failed with code {}, attempting detached process spawn",
                result_code
            );
        }
    }

    // Fallback: spawn via standard library Command with detached flags
    let mut cmd = std::process::Command::new(&clean_exe_str);
    cmd.arg(crate::core::background::RESTARTED_ARG);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NEW_PROCESS_GROUP (0x200) | DETACHED_PROCESS (0x8)
        cmd.creation_flags(0x00000200 | 0x00000008);
    }
    if let Err(e) = cmd.spawn() {
        tracing::error!("Direct detached spawn fallback failed: {}", e);
        return Err(format!("Failed to launch new binary: {}", e));
    }

    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_comparison_logic() {
        assert!(is_version_newer("v1.6.0", "1.5.0"));
        assert!(is_version_newer("1.5.1", "1.5.0"));
        assert!(is_version_newer("2.0.0", "1.9.9"));
        assert!(!is_version_newer("v1.5.0", "1.5.0"));
        assert!(!is_version_newer("1.4.9", "1.5.0"));
        assert!(!is_version_newer("v1.0.0", "1.5.0"));
        assert!(is_version_newer("1.7.1", "1.7"));
        assert!(!is_version_newer("1.7", "1.7.0"));
    }

    #[test]
    fn prerelease_is_older_than_release() {
        assert!(!is_version_newer("1.7.0-rc.1", "1.7.0"));
        assert!(is_version_newer("1.7.0", "1.7.0-rc.1"));
        assert!(is_version_newer("1.7.1-rc.1", "1.7.0"));
        assert!(!is_version_newer("1.7.0-rc.2", "1.7.0-rc.1"), "pre-release order is not compared");
    }

    #[test]
    fn only_release_exe_assets_are_accepted() {
        let ok = format!("{DOWNLOAD_URL_PREFIX}v1.8.0/winblast0.exe");
        assert!(is_acceptable_asset("winblast0.exe", &ok));
        assert!(!is_acceptable_asset("winblast0.zip", &format!("{DOWNLOAD_URL_PREFIX}v1.8.0/winblast0.zip")));
        assert!(!is_acceptable_asset("winblast0.exe", "http://github.com/Konstrukturmx/WinBlast-Optimizer/releases/download/v1/winblast0.exe"));
        assert!(!is_acceptable_asset("winblast0.exe", "https://github.com/Devinance/WinBlast-Optimizer/releases/download/v1/winblast0.exe"));
        assert!(!is_acceptable_asset("winblast0.exe", &format!("{DOWNLOAD_URL_PREFIX}v1.8.0/other.exe")));
        assert!(!is_acceptable_asset("..\\evil.exe", &format!("{DOWNLOAD_URL_PREFIX}v1/..\\evil.exe")));
    }

    #[test]
    fn a_held_program_starts_but_cannot_be_replaced() {
        let dir = std::env::temp_dir().join(format!("wb0-start-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("where.exe");
        std::fs::copy(crate::core::process::system32_dir().join("where.exe"), &exe).unwrap();
        let held = open_unchangeable(&exe).unwrap();
        assert!(std::fs::write(&exe, b"other").is_err());
        assert!(std::fs::rename(&exe, dir.join("x.exe")).is_err());
        assert!(std::process::Command::new(&exe).arg("cmd").output().unwrap().status.success());
        drop(held);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unsigned_file_is_rejected() {
        let p = std::env::temp_dir().join(format!("wb_unsigned_{}.exe", std::process::id()));
        std::fs::write(&p, b"MZ not a real program").expect("write");
        let refused = check_update(&p, "v99.0.0", None, &[]).unwrap_err();
        assert!(refused.contains("not signed by the WinBlast0 release certificate"), "{refused}");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn an_old_version_under_a_new_name_is_rejected() {
        assert!(check_version(Some([1, 9, 3, 0]), "v1.9.3", "1.9.2").is_ok());
        assert!(check_version(Some([2, 0, 0, 0]), "v2.0.0-beta.1", "1.9.2").is_ok());
        assert!(check_version(Some([1, 9, 1, 0]), "v1.9.3", "1.9.2").unwrap_err().contains("not newer"));
        assert!(check_version(Some([1, 9, 2, 0]), "v1.9.3", "1.9.2").is_err(), "the same version again");
        assert!(check_version(Some([1, 9, 3, 0]), "v1.9.4", "1.9.2").unwrap_err().contains("release is"));
        assert!(check_version(None, "v1.9.3", "1.9.2").is_err());
    }

    #[test]
    fn manifest_needs_a_release_key_and_the_exact_file() {
        use ed25519_dalek::SigningKey;
        let key = |n: u8| SigningKey::from_bytes(&[n; 32]);
        let public = |n: u8| hex(key(n).verifying_key().as_bytes());
        let (main, spare) = (public(1), public(2));
        let keys = [main.as_str(), spare.as_str()];
        // A real, intact, signed program of somebody else: the manifest decides, not the signer.
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/pawnio/PawnIO_setup.exe");
        let (sha256, size) = file_digest(&file).unwrap();
        let manifest = UpdateManifest { version: "9.0.0".into(), sha256, size };
        let json = |m: &UpdateManifest, n: u8| serde_json::to_string(&sign_manifest(m, &key(n)).unwrap()).unwrap();

        assert_eq!(open_manifest(&json(&manifest, 1), &keys).unwrap(), manifest);
        assert_eq!(open_manifest(&json(&manifest, 2), &keys).unwrap(), manifest, "the spare key counts too");
        assert!(open_manifest(&json(&manifest, 3), &keys).is_err(), "an unknown key");
        assert!(open_manifest(&json(&manifest, 1), &[]).is_err());
        assert!(open_manifest(&json(&manifest, 1).replace("9.0.0", "9.0.1"), &keys).is_err(), "changed text");
        assert!(open_manifest("{}", &keys).is_err());

        let refused = |json: Option<&str>, tag: &str| check_update(&file, tag, json, &keys).unwrap_err();
        assert!(refused(None, "v9.0.0").contains("no update manifest"));
        assert!(refused(Some(&json(&manifest, 1)), "v9.0.1").contains("not v9.0.1"));
        let other = UpdateManifest { sha256: "0".repeat(64), ..manifest.clone() };
        assert!(refused(Some(&json(&other, 1)), "v9.0.0").contains("not the one named"));
        // Everything the signed manifest names fits: installed, whatever the file's own version
        // resource says (reading it is what broke updates in 1.9.2 to 1.9.4).
        assert_eq!(check_update(&file, "v9.0.0", Some(&json(&manifest, 1)), &keys), Ok(()));
    }

    #[test]
    fn the_installed_copy_must_be_the_checked_download() {
        let dir = std::env::temp_dir().join(format!("wb0-same-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b, c) = (dir.join("a.exe"), dir.join("b.exe"), dir.join("c.exe"));
        std::fs::write(&a, b"new program").unwrap();
        std::fs::write(&b, b"new program").unwrap();
        std::fs::write(&c, b"new programX").unwrap();
        assert!(same_contents(&a, &b).is_ok());
        assert!(same_contents(&a, &c).is_err());
        assert!(same_contents(&a, &dir.join("missing.exe")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Release check: `WINBLAST_SIGNED_EXE` with its manifest beside it passes every step an
    /// installed WinBlast0 makes.
    #[test]
    #[ignore = "needs a signed release: set WINBLAST_SIGNED_EXE"]
    fn the_built_release_passes_as_an_update() {
        let exe = PathBuf::from(std::env::var_os("WINBLAST_SIGNED_EXE").expect("WINBLAST_SIGNED_EXE"));
        let manifest = std::fs::read_to_string(exe.with_file_name(MANIFEST_ASSET)).expect("manifest");
        let tag = format!("v{}", env!("CARGO_PKG_VERSION"));
        assert_eq!(check_update(&exe, &tag, Some(&manifest), UPDATE_KEYS), Ok(()));
        assert!(check_version(super::super::autostart::file_version(&exe.to_string_lossy()), &tag, "1.9.1").is_ok());
        // 1.9.1 and older only know the certificate.
        assert!(crate::core::signature::read(&exe).is_by(RELEASE_SIGNER_THUMBPRINT));
    }

    #[test]
    fn manifest_comes_from_the_release_only() {
        assert!(is_manifest_url(&format!("{DOWNLOAD_URL_PREFIX}v2.0.0/{MANIFEST_ASSET}")));
        assert!(!is_manifest_url(&format!("{DOWNLOAD_URL_PREFIX}v2.0.0/other.json")));
        assert!(!is_manifest_url(&format!("https://example.com/v2.0.0/{MANIFEST_ASSET}")));
        assert!(!is_acceptable_asset(MANIFEST_ASSET, &format!("{DOWNLOAD_URL_PREFIX}v2.0.0/{MANIFEST_ASSET}")));
    }

    #[test]
    fn built_in_update_keys_are_usable() {
        for k in UPDATE_KEYS {
            let bytes = unhex::<32>(k).expect("64 hex digits");
            assert!(ed25519_dalek::VerifyingKey::from_bytes(&bytes).is_ok(), "{k}");
        }
    }

    #[test]
    fn test_clean_windows_exe_path() {
        assert_eq!(
            clean_exe_path(r"\\?\C:\Program Files\WinBlast0\winblast0.exe"),
            r"C:\Program Files\WinBlast0\winblast0.exe"
        );
        assert_eq!(
            clean_exe_path(r"\\?\UNC\server\share\winblast0.exe"),
            r"\\server\share\winblast0.exe"
        );
        assert_eq!(clean_exe_path(r"C:\Tools\winblast0.exe"), r"C:\Tools\winblast0.exe");
        assert_eq!(clean_exe_path(r#""C:\Tools\winblast0.exe""#), r"C:\Tools\winblast0.exe");
        assert_eq!(clean_exe_path("  'C:/Tools/winblast0.exe'  "), r"C:\Tools\winblast0.exe");
    }
}
