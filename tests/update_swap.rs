//! The update swap as the running program sees it (1.9.2 to 1.9.4 refused every update).
//!
//! The updater renames the running exe away and copies the new one to its path. Windows still
//! lists the running program under that path, so GetFileVersionInfo on it returns the running
//! version, not the new file's. The installed copy is therefore checked by its bytes. This test
//! has its own binary because it renames that binary while it runs.

use winblast0::core::autostart::file_version;
use winblast0::core::updater::same_contents;

/// Puts the running test exe back even when an assertion fails.
struct PutBack {
    me: std::path::PathBuf,
    old: std::path::PathBuf,
}

impl Drop for PutBack {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.me);
        let _ = std::fs::rename(&self.old, &self.me);
    }
}

#[test]
fn a_file_copied_over_the_running_program_is_checked_by_content() {
    let other = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/pawnio/PawnIO_setup.exe");
    let other_version = file_version(&other.to_string_lossy());
    assert!(other_version.is_some(), "the PawnIO setup has a version resource");

    let me = std::env::current_exe().unwrap();
    let old = me.with_extension("exe.old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&me, &old).unwrap();
    let guard = PutBack { me: me.clone(), old: old.clone() };
    std::fs::copy(&other, &me).unwrap();

    let seen = file_version(&me.to_string_lossy());
    println!("version at the running program's path after the copy: {seen:?}, file's own: {other_version:?}");

    assert!(same_contents(&other, &me).is_ok(), "the copy is the checked file");
    assert!(same_contents(&old, &me).is_err(), "the running program is not the new file");
    drop(guard);
    assert!(me.is_file());
}
