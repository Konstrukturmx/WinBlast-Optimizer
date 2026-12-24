//! The official PawnIO setup, shipped inside winblast0.exe (signed by namazso; PawnIO is
//! GPL-2.0 with its modules under LGPL-2.1).
//!
//! Since 1.9.4 WinBlast0 installs PawnIO by itself when it runs as administrator and finds it
//! missing or older than the shipped one (setting "PawnIO driver", on by default; switching it
//! off removes PawnIO). The shipped setup is tried first; if it cannot be used, the latest
//! setup is downloaded from namazso's GitHub releases. Either file runs only when Windows trusts
//! its signature and the certificate is namazso.eu's.

use std::path::PathBuf;
use std::time::Duration;

/// The setup as shipped (`PawnIO_setup.exe` from github.com/namazso/PawnIO.Setup releases).
const SETUP: &[u8] = include_bytes!("../../assets/pawnio/PawnIO_setup.exe");
/// Version of the shipped setup.
pub const BUNDLED_VERSION: &str = "2.2.0";
/// Name on the certificate the setup is signed with (its simple display name).
const PUBLISHER: &str = "namazso.eu";
/// GitHub API address of the latest PawnIO setup release.
const LATEST_API: &str = "https://api.github.com/repos/namazso/PawnIO.Setup/releases/latest";
/// Downloads are accepted only from this release folder.
const DOWNLOAD_PREFIX: &str = "https://github.com/namazso/PawnIO.Setup/releases/download/";
const SETUP_NAME: &str = "PawnIO_setup.exe";

/// What the sensor card offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    /// PawnIO is installed and at least as new as the shipped one.
    Installed,
    /// Not installed: offer Install.
    Install,
    /// Installed but older than the shipped setup: offer Update.
    Update,
    /// Not installed and WinBlast0 runs without administrator rights: offer "Restart as admin".
    NeedsAdmin,
}

/// `DisplayVersion` of the installed PawnIO, from its uninstall key.
pub fn installed_version() -> Option<String> {
    super::pawnio::uninstall_value("DisplayVersion")
}

/// Numeric parts of a version ("2.2.0" → [2, 2, 0]); text after a part is ignored.
fn parts(v: &str) -> Vec<u32> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|p| p.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0))
        .collect()
}

/// True when `installed` is older than `bundled`.
pub fn is_older(installed: &str, bundled: &str) -> bool {
    let (mut a, mut b) = (parts(installed), parts(bundled));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a < b
}

/// What to offer, from the facts (pure, for tests).
pub fn offer_for(installed: Option<&str>, elevated: bool) -> Offer {
    match installed {
        Some(v) if is_older(v, BUNDLED_VERSION) => {
            if elevated {
                Offer::Update
            } else {
                Offer::NeedsAdmin
            }
        }
        Some(_) => Offer::Installed,
        None if elevated => Offer::Install,
        None => Offer::NeedsAdmin,
    }
}

/// Install without asking? Only when the setting is on, WinBlast0 runs as administrator (the
/// offer says so), PawnIO is missing or outdated, and this run has not tried yet (pure, for tests).
pub fn should_auto_install(offer: Offer, setting_on: bool, tried: bool) -> bool {
    setting_on && !tried && matches!(offer, Offer::Install | Offer::Update)
}

/// What to offer on this PC now.
pub fn offer() -> Offer {
    let installed = if super::pawnio::pawnio_installed() {
        Some(installed_version().unwrap_or_else(|| BUNDLED_VERSION.to_string()))
    } else {
        None
    };
    offer_for(installed.as_deref(), crate::core::elevation::is_elevated())
}

/// Where a setup came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Shipped,
    GitHub,
}

/// Keep a staged setup only when Windows trusts its signature and it is namazso's.
fn check_staged(exe: &std::path::Path) -> Result<(), String> {
    let sig = crate::core::signature::read(exe);
    if !sig.is_trusted_from(PUBLISHER) {
        let _ = std::fs::remove_file(exe);
        return Err(format!(
            "The PawnIO setup signature is not valid ({}, certificate of \"{}\")",
            sig.describe(),
            sig.signer
        ));
    }
    Ok(())
}

/// Write the setup into the admin-only folder and check its signature there.
fn stage(source: Source) -> Result<PathBuf, String> {
    let dir = crate::core::updater::admin_only_dir("pawnio")?;
    let exe = dir.join(SETUP_NAME);
    let _ = std::fs::remove_file(&exe);
    match source {
        Source::Shipped => {
            std::fs::write(&exe, SETUP).map_err(|e| format!("Could not write {}: {e}", exe.display()))?;
        }
        Source::GitHub => {
            let url = latest_setup_url()?;
            crate::core::updater::fetch_file(&url, &exe, "180", "52428800")?;
        }
    }
    check_staged(&exe)?;
    Ok(exe)
}

/// Download address of the latest setup, from the GitHub API answer `json`, if it is a release
/// not older than the shipped one and its file lies in namazso's release folder (pure, for tests).
fn setup_url_from(json: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("Unreadable release list: {e}"))?;
    let tag = v.get("tag_name").and_then(serde_json::Value::as_str).unwrap_or_default();
    if tag.is_empty() || is_older(tag, BUNDLED_VERSION) {
        return Err(format!("The latest PawnIO release ({tag}) is older than {BUNDLED_VERSION}"));
    }
    v.get("assets")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|a| a.get("name").and_then(serde_json::Value::as_str) == Some(SETUP_NAME))
        .filter_map(|a| a.get("browser_download_url").and_then(serde_json::Value::as_str))
        .find(|u| {
            u.strip_prefix(DOWNLOAD_PREFIX)
                .and_then(|rest| rest.split_once('/'))
                .is_some_and(|(t, name)| !t.is_empty() && !t.contains("..") && name == SETUP_NAME)
        })
        .map(str::to_string)
        .ok_or_else(|| format!("The latest PawnIO release has no {SETUP_NAME}"))
}

fn latest_setup_url() -> Result<String, String> {
    setup_url_from(&crate::core::updater::fetch_url_json(LATEST_API)?)
}

fn run(args: &[&str]) -> Result<(), String> {
    run_from(Source::Shipped, args)
}

fn run_from(source: Source, args: &[&str]) -> Result<(), String> {
    if !crate::core::elevation::is_elevated() {
        return Err("Installing PawnIO needs administrator rights; restart WinBlast0 as administrator.".to_string());
    }
    let exe = stage(source)?;
    let out = crate::core::process::SilentCommand::new(&exe)
        .args(args)
        .timeout(Duration::from_secs(180))
        .output()
        .map_err(|e| format!("The PawnIO setup could not be started: {e}"));
    let _ = std::fs::remove_file(&exe);
    let out = out?;
    // 3010 = done, a restart completes it.
    match out.status.code() {
        Some(0) | Some(3010) => Ok(()),
        Some(c) => Err(format!("The PawnIO setup ended with code {c}")),
        None => Err("The PawnIO setup was stopped".to_string()),
    }
}

/// Install (or update) PawnIO silently; needs administrator rights. The shipped setup first,
/// then the latest one from GitHub. The CPU reader picks the driver up at its next read.
pub fn install() -> Result<(), String> {
    let installed = || super::pawnio::pawnio_installed() && installed_version().is_none_or(|v| !is_older(&v, BUNDLED_VERSION));
    let shipped = run_from(Source::Shipped, &["-install", "-silent"]);
    if shipped.is_ok() && installed() {
        super::cpu_temp::reset_driver();
        return Ok(());
    }
    let first = shipped.err().unwrap_or_else(|| "The PawnIO setup finished, but PawnIO is not installed".to_string());
    tracing::warn!("Shipped PawnIO setup: {first}; trying the latest setup from GitHub");
    match run_from(Source::GitHub, &["-install", "-silent"]) {
        Ok(()) if installed() => {
            super::cpu_temp::reset_driver();
            Ok(())
        }
        Ok(()) => Err(format!("{first}; the setup from GitHub finished, but PawnIO is not installed")),
        Err(e) => Err(format!("{first}; GitHub: {e}")),
    }
}

/// Remove PawnIO silently (Settings, and the VM test).
pub fn uninstall() -> Result<(), String> {
    super::cpu_temp::reset_driver();
    run(&["-uninstall", "-silent"])
}

/// The shipped setup's publisher, for the Settings text.
pub fn publisher() -> &'static str {
    PUBLISHER
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_order() {
        assert!(is_older("2.1.0", "2.2.0"));
        assert!(is_older("2.2", "2.2.1"));
        assert!(!is_older("2.2.0", "2.2.0"));
        // The registry reports 2.2.0 as "2.2.0.0" (seen in the VM).
        assert!(!is_older("2.2.0.0", "2.2.0"));
        assert_eq!(offer_for(Some("2.2.0.0"), true), Offer::Installed);
        assert!(!is_older("2.2", "2.2.0"));
        assert!(!is_older("v3.0.0", "2.2.0"));
        assert!(is_older("garbage", "2.2.0"));
    }

    #[test]
    fn offer_needs_a_click_and_admin_rights() {
        assert_eq!(offer_for(None, true), Offer::Install);
        assert_eq!(offer_for(None, false), Offer::NeedsAdmin);
        assert_eq!(offer_for(Some("2.2.0"), false), Offer::Installed);
        assert_eq!(offer_for(Some("2.0.1"), true), Offer::Update);
        assert_eq!(offer_for(Some("2.0.1"), false), Offer::NeedsAdmin);
    }

    #[test]
    fn the_shipped_setup_carries_the_expected_certificate_name() {
        // The VM run of 1.9.4 refused the real setup because this name was wrong.
        // The bytes inside this program, not the source folder: the VM has only the program.
        let path = std::env::temp_dir().join(format!("wb-pawnio-{}.exe", uuid::Uuid::new_v4()));
        std::fs::write(&path, SETUP).unwrap();
        let sig = crate::core::signature::read(&path);
        let _ = std::fs::remove_file(&path);
        assert!(sig.is_intact(), "{sig:?}");
        assert!(sig.signer.eq_ignore_ascii_case(PUBLISHER), "certificate name {:?}", sig.signer);
    }

    #[test]
    fn github_fallback_takes_only_namazsos_release_file() {
        let release = |tag: &str, name: &str, url: &str| {
            serde_json::json!({"tag_name": tag, "assets": [{"name": name, "browser_download_url": url}]}).to_string()
        };
        let good = "https://github.com/namazso/PawnIO.Setup/releases/download/2.3.0/PawnIO_setup.exe";
        assert_eq!(setup_url_from(&release("2.3.0", SETUP_NAME, good)).unwrap(), good);
        assert!(setup_url_from(&release("2.2.0", SETUP_NAME, good)).is_ok(), "same version");
        assert!(setup_url_from(&release("2.1.0", SETUP_NAME, good)).is_err(), "older than shipped");
        assert!(setup_url_from(&release("2.3.0", "other.exe", good)).is_err());
        for bad in [
            "https://evil.example/namazso/PawnIO.Setup/releases/download/2.3.0/PawnIO_setup.exe",
            "http://github.com/namazso/PawnIO.Setup/releases/download/2.3.0/PawnIO_setup.exe",
            "https://github.com/someone/PawnIO.Setup/releases/download/2.3.0/PawnIO_setup.exe",
            "https://github.com/namazso/PawnIO.Setup/releases/download/../x/PawnIO_setup.exe",
            "https://github.com/namazso/PawnIO.Setup/releases/download/2.3.0/sub/PawnIO_setup.exe",
        ] {
            assert!(setup_url_from(&release("2.3.0", SETUP_NAME, bad)).is_err(), "{bad}");
        }
        assert!(setup_url_from("not json").is_err());
    }

    #[test]
    fn auto_install_runs_once_only_when_allowed() {
        assert!(should_auto_install(Offer::Install, true, false));
        assert!(should_auto_install(Offer::Update, true, false));
        assert!(!should_auto_install(Offer::Install, true, true), "once per run");
        assert!(!should_auto_install(Offer::Install, false, false), "switched off");
        assert!(!should_auto_install(Offer::NeedsAdmin, true, false), "no admin rights");
        assert!(!should_auto_install(Offer::Installed, true, false));
    }

    #[test]
    fn shipped_setup_is_the_signed_pe() {
        assert!(SETUP.len() > 1_000_000 && &SETUP[..2] == b"MZ");
    }
}
