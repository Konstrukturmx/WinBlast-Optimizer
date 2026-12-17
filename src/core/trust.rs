//! Who owns a file or folder. An elevated WinBlast0 must not use data or programs that another,
//! less privileged account could have put there.

use std::path::Path;

use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, SetNamedSecurityInfoW,
    SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    EqualSid, GetAce, GetSecurityDescriptorControl, GetSecurityDescriptorDacl, GetSecurityDescriptorOwner,
    GetTokenInformation, IsWellKnownSid, TokenUser, WinBuiltinAdministratorsSid, WinLocalSystemSid,
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, OBJECT_SECURITY_INFORMATION,
    OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SE_DACL_PROTECTED, TOKEN_QUERY, TOKEN_USER, UNPROTECTED_DACL_SECURITY_INFORMATION,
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

/// Owned by administrators or the system only (programs to run elevated).
pub fn is_admin_owned(path: &Path) -> bool {
    !is_link(path) && ownership(path).is_some_and(|o| o.admin)
}

// File and folder rights (winnt.h). The generic ones are normally mapped already when an entry is
// stored, but a hand-written entry may keep them.
const WRITE_DATA_OR_ADD_FILE: u32 = 0x2;
const APPEND_DATA_OR_ADD_FOLDER: u32 = 0x4;
const DELETE_CHILD: u32 = 0x40;
const DELETE: u32 = 0x1_0000;
const WRITE_DAC: u32 = 0x4_0000;
const WRITE_OWNER: u32 = 0x8_0000;
const GENERIC_ALL: u32 = 0x1000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;

/// Rights that let somebody change a file or put files into a folder.
const CHANGE: u32 = WRITE_DATA_OR_ADD_FILE
    | APPEND_DATA_OR_ADD_FOLDER
    | DELETE_CHILD
    | DELETE
    | WRITE_DAC
    | WRITE_OWNER
    | GENERIC_ALL
    | GENERIC_WRITE;
/// Rights on a folder further up that let somebody swap what is below it. Adding new entries
/// (which Windows allows everybody on `C:\`) does not.
const SWAP_BELOW: u32 = DELETE_CHILD | DELETE | WRITE_DAC | WRITE_OWNER | GENERIC_ALL;

/// Does any account other than administrators, SYSTEM and TrustedInstaller hold one of `rights`?
/// `None` when the permissions cannot be read.
fn others_have(path: &Path, rights: u32) -> Option<bool> {
    const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
    const INHERIT_ONLY_ACE: u8 = 0x8;
    // Deny entries never give anything; mandatory-label and audit entries are not in a DACL.
    const DENY_TYPES: [u8; 4] = [1, 6, 10, 12];
    // SAFETY: the descriptor is freed after the last use of the DACL pointer into it, and every
    // entry is read at the address Windows returned for it.
    unsafe {
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut sd = PSECURITY_DESCRIPTOR::default();
        let rc = GetNamedSecurityInfoW(
            &HSTRING::from(path.as_os_str()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&mut dacl),
            None,
            &mut sd,
        );
        if rc.is_err() {
            return None;
        }
        // No DACL at all: everybody may do everything.
        let mut found = dacl.is_null();
        if !dacl.is_null() {
            for i in 0..(*dacl).AceCount as u32 {
                let mut ace = std::ptr::null_mut();
                if GetAce(dacl, i, &mut ace).is_err() || ace.is_null() {
                    found = true;
                    break;
                }
                let header = *ace.cast::<ACE_HEADER>();
                if header.AceFlags & INHERIT_ONLY_ACE != 0 || DENY_TYPES.contains(&header.AceType) {
                    continue;
                }
                let entry = ace.cast::<ACCESS_ALLOWED_ACE>();
                if (*entry).Mask & rights == 0 {
                    continue;
                }
                // Conditional and object entries have another layout; nobody needs them here.
                let sid = PSID(std::ptr::addr_of_mut!((*entry).SidStart).cast());
                let trusted = header.AceType == ACCESS_ALLOWED_ACE_TYPE
                    && (IsWellKnownSid(sid, WinBuiltinAdministratorsSid).as_bool()
                        || IsWellKnownSid(sid, WinLocalSystemSid).as_bool()
                        || is_trusted_installer(sid));
                if !trusted {
                    found = true;
                    break;
                }
            }
        }
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        Some(found)
    }
}

/// Owned by administrators or the system, not a link, and nobody else may change it.
pub fn only_admins_can_change(path: &Path) -> bool {
    is_admin_owned(path) && others_have(path, CHANGE) == Some(false)
}

/// A program file that only administrators can change or replace: the file, its folder, and
/// every folder above. Such a program may be started elevated without asking.
pub fn is_protected_program(file: &Path) -> bool {
    if !file.is_absolute() || !file.is_file() || !only_admins_can_change(file) {
        return false;
    }
    let mut above = file.ancestors().skip(1);
    // Never directly in the root of a drive: anybody may add files beside it there.
    let Some(folder) = above.next().filter(|f| f.parent().is_some()) else { return false };
    only_admins_can_change(folder) && above.all(nobody_else_can_swap)
}

/// A folder above a program: not a link, owned by administrators or the system, and nobody else
/// may move, remove or re-permit what is in it.
fn nobody_else_can_swap(folder: &Path) -> bool {
    !is_link(folder) && ownership(folder).is_some_and(|o| o.admin) && others_have(folder, SWAP_BELOW) == Some(false)
}

/// A program file of an installed Store package, such as WinGet, for an account without admin
/// rights. Only administrators may read the permissions of `Program Files\WindowsApps`, so
/// [`is_protected_program`] refuses everything below it for other accounts. Windows' own package
/// register stands in for that one folder: the file must lie in the folder Windows reports for an
/// installed package of `family`, directly inside `WindowsApps`. The file and every folder of the
/// package must pass [`only_admins_can_change`], and `Program Files` and everything above it the
/// same check as in [`is_protected_program`].
pub fn is_package_program(file: &Path, family: &str) -> bool {
    let plain = file.components().all(|c| c != std::path::Component::ParentDir);
    if !plain || !file.is_absolute() || !file.is_file() || !only_admins_can_change(file) {
        return false;
    }
    let Some(program_files) = crate::core::process::known_program_files_dir() else { return false };
    let apps = program_files.join("WindowsApps");
    let Some(root) = package_paths(family).into_iter().find(|root| {
        root.parent().is_some_and(|p| same_path(p, &apps)) && is_below(file, root)
    }) else {
        return false;
    };
    let package_folders = file.ancestors().skip(1).take_while(|f| is_below(f, &root) || same_path(f, &root));
    package_folders.into_iter().all(only_admins_can_change)
        && !is_link(&apps)
        && program_files.ancestors().all(nobody_else_can_swap)
}

/// Case-insensitive path comparison, as Windows compares file names.
fn same_path(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

/// Is `path` strictly inside `folder`?
fn is_below(path: &Path, folder: &Path) -> bool {
    path.ancestors().skip(1).any(|a| same_path(a, folder))
}

/// Install folders of the packages of `family` that are installed for this account.
fn package_paths(family: &str) -> Vec<std::path::PathBuf> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
    use windows::Win32::Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily};
    let family = HSTRING::from(family);
    let (mut count, mut len) = (0u32, 0u32);
    // SAFETY: the first call only asks for the sizes; the second gets buffers of those sizes, and
    // the name pointers it fills point into `names`, which lives until the end of the function.
    unsafe {
        let rc = GetPackagesByPackageFamily(&family, &mut count, None, &mut len, None);
        if rc != ERROR_INSUFFICIENT_BUFFER || count == 0 {
            return Vec::new();
        }
        let mut full = vec![PWSTR::null(); count as usize];
        let mut names = vec![0u16; len as usize];
        let rc = GetPackagesByPackageFamily(
            &family,
            &mut count,
            Some(full.as_mut_ptr()),
            &mut len,
            Some(PWSTR(names.as_mut_ptr())),
        );
        if rc != ERROR_SUCCESS {
            return Vec::new();
        }
        full.truncate(count as usize);
        full.iter()
            .filter_map(|name| {
                let name = PCWSTR(name.0);
                let mut n = 0u32;
                if GetPackagePathByFullName(name, &mut n, None) != ERROR_INSUFFICIENT_BUFFER || n == 0 {
                    return None;
                }
                let mut buf = vec![0u16; n as usize];
                if GetPackagePathByFullName(name, &mut n, Some(PWSTR(buf.as_mut_ptr()))) != ERROR_SUCCESS {
                    return None;
                }
                let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                Some(std::path::PathBuf::from(String::from_utf16(&buf[..end]).ok()?))
            })
            .collect()
    }
}

/// Set owner and permissions of `path` from an SDDL text.
fn apply_sddl(path: &Path, sddl: &str, parts: OBJECT_SECURITY_INFORMATION) -> Result<(), String> {
    // SAFETY: owner and DACL point into the descriptor, which is freed after the last use.
    unsafe {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(sddl), SDDL_REVISION_1, &mut sd, None)
            .map_err(|e| e.message())?;
        let mut owner = PSID::default();
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let (mut present, mut defaulted) = (Default::default(), Default::default());
        let read = GetSecurityDescriptorOwner(sd, &mut owner, &mut defaulted)
            .and_then(|()| GetSecurityDescriptorDacl(sd, &mut present, &mut dacl, &mut defaulted));
        let name = HSTRING::from(path.as_os_str());
        let result = read.map_err(|e| e.message()).and_then(|()| {
            // Permissions first: the present owner may always change those, and they carry the
            // right to change the owner.
            let set = |what, o, d| {
                SetNamedSecurityInfoW(&name, SE_FILE_OBJECT, what, o, None, d, None)
                    .ok()
                    .map_err(|e| format!("{}: {}", path.display(), e.message()))
            };
            set(parts | DACL_SECURITY_INFORMATION, None, Some(dacl as *const ACL))?;
            set(OWNER_SECURITY_INFORMATION, Some(owner), None)
        });
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        result
    }
}

/// Administrators own it; only they and the system may write, every user may read.
const ADMINS_ONLY: &str = "O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1200a9;;;BU)";

/// Give an existing folder the permissions [`ADMINS_ONLY`].
fn restrict_to_admins(dir: &Path) -> Result<(), String> {
    apply_sddl(dir, ADMINS_ONLY, PROTECTED_DACL_SECURITY_INFORMATION)
}

/// Create a folder that only administrators can write to from its first moment. An error when
/// there is something of that name already.
pub fn create_protected_dir(dir: &Path) -> Result<(), String> {
    use windows::Win32::Security::SECURITY_ATTRIBUTES;
    use windows::Win32::Storage::FileSystem::CreateDirectoryW;
    // SAFETY: the descriptor lives until the folder was created and is freed once.
    unsafe {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(ADMINS_ONLY), SDDL_REVISION_1, &mut sd, None)
            .map_err(|e| e.message())?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0,
            bInheritHandle: false.into(),
        };
        let made = CreateDirectoryW(&HSTRING::from(dir.as_os_str()), Some(&attributes));
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        made.map_err(|e| format!("{}: {}", dir.display(), e.message()))
    }
}

/// Administrators own it and it has the permissions of the folder it is in, no others.
pub(crate) fn adopt(path: &Path) -> Result<(), String> {
    apply_sddl(path, "O:BAD:", UNPROTECTED_DACL_SECURITY_INFORMATION)
}

/// Make a data folder safe for an elevated process and say which files in it were set aside.
///
/// The folder is created, or it must be one that nobody but administrators could ever have
/// prepared. Closing one that belongs to a user is not enough: what is in it may be planted, and
/// whoever opened it before keeps the access. Such a folder is an error, for the caller to move
/// away. Files in a good folder that others own or can change are renamed to `*.untrusted`.
pub fn secure_data_dir(dir: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    if std::fs::symlink_metadata(dir).is_err() {
        create_protected_dir(dir)?;
    }
    if is_link(dir) {
        return Err(format!("{} is a link", dir.display()));
    }
    // Adding files is what Windows lets everybody do in a new ProgramData folder; those files are
    // looked at below.
    if !is_admin_owned(dir) || others_have(dir, SWAP_BELOW) != Some(false) {
        return Err(format!("{} can be controlled by other programs", dir.display()));
    }
    if !ownership(dir).is_some_and(|o| o.protected) || !only_admins_can_change(dir) {
        restrict_to_admins(dir)?;
    }
    let mut aside = Vec::new();
    for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "untrusted") || only_admins_can_change(&p) {
            continue;
        }
        let mut name = p.clone().into_os_string();
        name.push(format!("-{}.untrusted", chrono::Local::now().format("%Y%m%d%H%M%S")));
        tracing::warn!("{} could have been changed by other programs; set aside", p.display());
        std::fs::rename(&p, &name).map_err(|e| format!("{}: {e}", p.display()))?;
        aside.push(name.into());
    }
    if only_admins_can_change(dir) {
        Ok(aside)
    } else {
        Err(format!("{} could not be restricted to administrators", dir.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_files_are_admin_owned_and_own_files_are_not() {
        let sys = crate::core::process::system32_dir().join("kernel32.dll");
        let o = ownership(&sys).expect("readable");
        assert!(o.admin, "{o:?}");
        assert!(is_admin_owned(&sys));
        let p = std::env::temp_dir().join(format!("wb0-trust-{}", std::process::id()));
        std::fs::write(&p, b"x").unwrap();
        let o = ownership(&p).expect("readable");
        // An elevated test run creates files owned by Administrators.
        assert!(o.own || o.admin, "{o:?}");
        std::fs::remove_file(&p).unwrap();
        assert_eq!(ownership(&p), None);
        assert!(!is_admin_owned(&p));
    }

    #[test]
    fn protected_programs_are_those_only_administrators_can_replace() {
        let sys = crate::core::process::system32_dir();
        assert!(is_protected_program(&sys.join("cmd.exe")));
        assert!(!is_protected_program(&sys), "a folder is no program");
        assert!(!is_protected_program(Path::new("cmd.exe")), "relative");
        assert!(!is_protected_program(&sys.join("no-such-file.exe")));
        // The folder of this test program and the temp folder belong to the user.
        assert!(!is_protected_program(&std::env::current_exe().unwrap()));
        let p = std::env::temp_dir().join(format!("wb0-prog-{}.exe", std::process::id()));
        std::fs::write(&p, b"x").unwrap();
        assert!(!is_protected_program(&p));
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn a_folder_of_the_user_is_never_taken_over() {
        let dir = std::env::temp_dir().join(format!("wb0-data-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("winblast0_ledger.db"), b"planted").unwrap();
        assert!(secure_data_dir(&dir).unwrap_err().contains("other programs"));
        assert!(dir.join("winblast0_ledger.db").is_file(), "left as it is");
        assert!(create_protected_dir(&dir).is_err(), "there already");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_access_of_other_accounts_is_seen() {
        let dir = std::env::temp_dir().join(format!("wb0-acl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Exact permission lists, nothing inherited: icacls /inheritance:r keeps entries the
        // folder got explicitly, which differ between PCs (the GitHub runner has one).
        // Only the permissions: the owner stays (a test without administrator rights cannot
        // make administrators the owner).
        let set = |aces: &str| unsafe {
            let mut sd = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(format!("D:P{aces}")), SDDL_REVISION_1, &mut sd, None)
                .unwrap();
            let mut dacl: *mut ACL = std::ptr::null_mut();
            let (mut present, mut defaulted) = (Default::default(), Default::default());
            GetSecurityDescriptorDacl(sd, &mut present, &mut dacl, &mut defaulted).unwrap();
            let what = DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;
            let rc = SetNamedSecurityInfoW(&HSTRING::from(dir.as_os_str()), SE_FILE_OBJECT, what, None, None, Some(dacl), None);
            let _ = LocalFree(Some(HLOCAL(sd.0)));
            assert!(rc.is_ok(), "set {aces}: {rc:?}");
        };
        let acl = || {
            let out = crate::core::process::SilentCommand::new("icacls.exe").args([dir.to_str().unwrap()]).output().unwrap();
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        const ADMINS: &str = "(A;OICI;FA;;;BA)";
        set(ADMINS);
        assert_eq!(others_have(&dir, CHANGE), Some(false), "administrators only\n{}", acl());
        set(&format!("{ADMINS}(A;OICI;0x1200a9;;;BU)"));
        assert_eq!(others_have(&dir, CHANGE), Some(false), "reading is fine\n{}", acl());
        set(&format!("{ADMINS}(A;OICIIO;0x1301bf;;;BU)"));
        assert_eq!(others_have(&dir, CHANGE), Some(false), "does not apply to the folder itself\n{}", acl());
        set(&format!("{ADMINS}(A;OICIIO;0x1301bf;;;BU)(A;;0x4;;;AU)"));
        assert_eq!(others_have(&dir, CHANGE), Some(true), "{}", acl());
        assert_eq!(others_have(&dir, SWAP_BELOW), Some(false), "adding folders replaces nothing\n{}", acl());
        set(&format!("{ADMINS}(A;OICIIO;0x1301bf;;;BU)(A;OICI;0x1301bf;;;AU)"));
        assert_eq!(others_have(&dir, SWAP_BELOW), Some(true), "{}", acl());
        assert_eq!(others_have(&dir.join("gone"), CHANGE), None);
        // The owner may always set the permissions back and delete.
        let _ = crate::core::process::SilentCommand::new("icacls.exe").args([dir.to_str().unwrap(), "/reset"]).output();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn paths_compare_as_windows_does() {
        let root = Path::new(r"C:\Program Files\WindowsApps\Pkg_1");
        assert!(same_path(root, Path::new(r"c:\program files\windowsapps\pkg_1")));
        assert!(is_below(Path::new(r"C:\PROGRAM FILES\WindowsApps\Pkg_1\a\b.exe"), root));
        assert!(!is_below(root, root), "a folder is not below itself");
        assert!(!is_below(Path::new(r"C:\Program Files\WindowsApps\Pkg_10\b.exe"), root), "a longer name is another folder");
    }

    #[test]
    fn only_files_of_an_installed_package_count() {
        const FAMILY: &str = "Microsoft.DesktopAppInstaller_8wekyb3d8bbwe";
        // A file this account wrote, wherever it is, never counts.
        let mine = std::env::temp_dir().join(format!("wb0-pkg-{}.exe", std::process::id()));
        std::fs::write(&mine, b"MZ").unwrap();
        assert!(!is_package_program(&mine, FAMILY));
        let _ = std::fs::remove_file(&mine);
        assert!(!is_package_program(Path::new("winget.exe"), FAMILY), "relative");
        assert!(!is_package_program(Path::new(r"C:\Windows\System32\cmd.exe"), FAMILY), "not in a package");
        assert!(package_paths("Nobody.Made_This_0000000000000").is_empty());
        // This PC's own WinGet, where it is installed: found for its family only.
        let Some(root) = package_paths(FAMILY).into_iter().next() else { return };
        let winget = root.join("winget.exe");
        if winget.is_file() {
            assert!(is_package_program(&winget, FAMILY), "{}", winget.display());
            assert!(!is_package_program(&winget, "Microsoft.WindowsCalculator_8wekyb3d8bbwe"), "another package");
            let detour = root.join("..").join(root.file_name().unwrap()).join("winget.exe");
            assert!(!is_package_program(&detour, FAMILY), "a path with ..");
        }
    }
}
