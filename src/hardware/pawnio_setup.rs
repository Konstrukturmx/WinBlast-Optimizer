//! The official PawnIO setup, shipped inside winblast0.exe (signed by namazso.eu; PawnIO is
//! GPL-2.0 with its modules under LGPL-2.1). WinBlast0 never installs the driver on its own: the
//! user clicks Install on the sensor card or in Settings, and only then the setup runs silently.

use std::path::PathBuf;
use std::time::Duration;

/// The setup as shipped (`PawnIO_setup.exe` from github.com/namazso/PawnIO.Setup releases).
const SETUP: &[u8] = include_bytes!("../../assets/pawnio/PawnIO_setup.exe");
/// Version of the shipped setup.
pub const BUNDLED_VERSION: &str = "2.2.0";
/// Subject of the certificate the shipped setup is signed with.
const PUBLISHER: &str = "namazso";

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

/// What to offer on this PC now.
pub fn offer() -> Offer {
    let installed = if super::pawnio::pawnio_installed() {
        Some(installed_version().unwrap_or_else(|| BUNDLED_VERSION.to_string()))
    } else {
        None
    };
    offer_for(installed.as_deref(), crate::core::elevation::is_elevated())
}

/// Write the shipped setup into the admin-only folder and check its signature there.
fn stage() -> Result<PathBuf, String> {
    let dir = crate::core::updater::admin_only_dir("pawnio")?;
    let exe = dir.join("PawnIO_setup.exe");
    std::fs::write(&exe, SETUP).map_err(|e| format!("Could not write {}: {e}", exe.display()))?;
    let sig = crate::core::signature::read(&exe);
    if sig.verdict != crate::core::signature::Verdict::Trusted {
        let _ = std::fs::remove_file(&exe);
        return Err(format!("The PawnIO setup signature is not valid ({})", sig.describe()));
    }
    Ok(exe)
}

fn run(args: &[&str]) -> Result<(), String> {
    if !crate::core::elevation::is_elevated() {
        return Err("Installing PawnIO needs administrator rights; restart WinBlast0 as administrator.".to_string());
    }
    let exe = stage()?;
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

/// Install (or update) PawnIO silently. Only on the user's click; needs administrator rights.
/// The CPU reader picks the driver up at its next read.
pub fn install() -> Result<(), String> {
    run(&["-install", "-silent"])?;
    if super::pawnio::pawnio_installed() {
        super::cpu_temp::reset_driver();
        Ok(())
    } else {
        Err("The PawnIO setup finished, but PawnIO is not installed".to_string())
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
    fn shipped_setup_is_the_signed_pe() {
        assert!(SETUP.len() > 1_000_000 && &SETUP[..2] == b"MZ");
    }
}
