//! Who owns a file or folder. An elevated WinBlast0 must not use data or programs that another,
//! less privileged account could have put there.

use std::path::Path;

use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
use windows::Win32::Security::{
    EqualSid, GetSecurityDescriptorControl, GetTokenInformation, IsWellKnownSid, TokenUser,
    WinBuiltinAdministratorsSid, WinLocalSystemSid, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SE_DACL_PROTECTED, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Owner and protection of a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ownership {
    /// Administrators, SYSTEM or TrustedInstaller.
    pub admin: bool,
    /// The account this process runs as.
    pub own: bool,
    /// Does not take over permissions from the parent folder.
    pub protected: bool,
}

fn is_own(owner: PSID) -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        // u64 keeps the buffer aligned for TOKEN_USER.
        let mut buf = [0u64; 32];
        let mut len = 0u32;
        let size = std::mem::size_of_val(&buf) as u32;
        let ok = GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr().cast()), size, &mut len).is_ok();
        let _ = CloseHandle(token);
        ok && EqualSid(owner, (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid).is_ok()
    }
}

/// `None` when it cannot be read.
pub fn ownership(path: &Path) -> Option<Ownership> {
    unsafe {
        let mut owner = PSID::default();
        let mut sd = PSECURITY_DESCRIPTOR::default();
        let rc = GetNamedSecurityInfoW(
            &HSTRING::from(path.as_os_str()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            None,
            None,
            &mut sd,
        );
        if rc.is_err() || owner.is_invalid() {
            if rc.is_ok() && !sd.0.is_null() {
                let _ = LocalFree(Some(HLOCAL(sd.0)));
            }
            return None;
        }
        let (mut control, mut revision) = (0u16, 0u32);
        let known = GetSecurityDescriptorControl(sd, &mut control, &mut revision).is_ok();
        let out = Ownership {
            admin: IsWellKnownSid(owner, WinBuiltinAdministratorsSid).as_bool()
                || IsWellKnownSid(owner, WinLocalSystemSid).as_bool()
                || is_trusted_installer(owner),
            own: is_own(owner),
            protected: known && control & SE_DACL_PROTECTED.0 != 0,
        };
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        Some(out)
    }
}

fn is_trusted_installer(owner: PSID) -> bool {
    use windows::Win32::Security::Authorization::ConvertStringSidToSidW;
    let mut sid = PSID::default();
    unsafe {
        let text = windows::core::w!("S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464");
        if ConvertStringSidToSidW(text, &mut sid).is_err() {
            return false;
        }
        let same = EqualSid(owner, sid).is_ok();
        let _ = LocalFree(Some(HLOCAL(sid.0)));
        same
    }
}

/// A link or junction that could lead somewhere else.
pub fn is_link(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
}

/// Owned by administrators, the system or the own account, and not a link.
pub fn is_trusted(path: &Path) -> bool {
    !is_link(path) && ownership(path).is_some_and(|o| o.admin || o.own)
}

/// Owned by administrators or the system only (programs to run elevated).
pub fn is_admin_owned(path: &Path) -> bool {
    !is_link(path) && ownership(path).is_some_and(|o| o.admin)
}

/// Only administrators and the system may write; everybody may read.
pub fn restrict_to_admins(dir: &Path) -> bool {
    let dir = dir.to_string_lossy().to_string();
    crate::core::process::SilentCommand::new("icacls.exe")
        .args([
            dir.as_str(),
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-32-544:(OI)(CI)F",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)F",
            "/grant:r",
            "*S-1-5-32-545:(OI)(CI)RX",
        ])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Make a data folder safe for an elevated process: no link, a trusted owner, writable by
/// administrators only. Files in it that another account created are set aside.
pub fn secure_data_dir(dir: &Path) -> Result<(), String> {
    if is_link(dir) {
        return Err(format!("{} is a link", dir.display()));
    }
    let before = ownership(dir).ok_or_else(|| format!("{}: owner unknown", dir.display()))?;
    if !before.admin && !before.own {
        return Err(format!("{} belongs to another account", dir.display()));
    }
    if !before.protected && !restrict_to_admins(dir) {
        return Err(format!("{} could not be restricted to administrators", dir.display()));
    }
    for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let p = e.path();
        if !is_trusted(&p) && p.extension().is_none_or(|x| x != "untrusted") {
            let mut aside = p.clone().into_os_string();
            aside.push(".untrusted");
            tracing::warn!("{} was not created by an administrator; set aside", p.display());
            std::fs::rename(&p, &aside).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_files_are_admin_owned_and_own_files_are_not() {
        let sys = crate::core::process::system32_dir().join("kernel32.dll");
        let o = ownership(&sys).expect("readable");
        assert!(o.admin, "{o:?}");
        assert!(is_admin_owned(&sys) && is_trusted(&sys));
        let p = std::env::temp_dir().join(format!("wb0-trust-{}", std::process::id()));
        std::fs::write(&p, b"x").unwrap();
        let o = ownership(&p).expect("readable");
        // An elevated test run creates files owned by Administrators.
        assert!(o.own || o.admin, "{o:?}");
        assert!(is_trusted(&p));
        std::fs::remove_file(&p).unwrap();
        assert_eq!(ownership(&p), None);
        assert!(!is_trusted(&p) && !is_admin_owned(&p));
    }
}
