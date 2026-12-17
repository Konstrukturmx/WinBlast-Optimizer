//! The update swap as the running program sees it. The updater is the most important path in
//! WinBlast0: if it breaks, users are stuck on the broken version. 1.9.2 to 1.9.4 refused every
//! update because, after the running exe was renamed away and the new one copied to its path,
//! Windows reported the running program's version for that path.
//!
//! This test runs the real install step (`install_staged`) over its own running exe, with a
//! manifest signed by a throwaway test key. It has its own binary because it renames that binary.

use ed25519_dalek::SigningKey;
use std::path::{Path, PathBuf};
use winblast0::core::updater::{file_digest, hex, install_staged, sign_manifest, UpdateManifest, MANIFEST_ASSET};

/// Puts the running test exe back even when an assertion fails.
struct PutBack {
    me: PathBuf,
    old: PathBuf,
}

impl Drop for PutBack {
    fn drop(&mut self) {
        if self.old.is_file() {
            let _ = std::fs::remove_file(&self.me);
            let _ = std::fs::rename(&self.old, &self.me);
        }
    }
}

/// A signed program that is not WinBlast0 and has another version: the manifest decides.
fn new_program() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/pawnio/PawnIO_setup.exe")
}

/// Stage `file` as release `tag` the way `download_release` does, with a manifest by `key`.
fn stage(dir: &Path, file: &Path, tag: &str, key: &SigningKey, sha_override: Option<String>) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let staged = dir.join("winblast0.exe");
    std::fs::copy(file, &staged).unwrap();
    let (sha256, size) = file_digest(&staged).unwrap();
    let manifest = UpdateManifest {
        version: tag.trim_start_matches('v').to_string(),
        sha256: sha_override.unwrap_or(sha256),
        size,
    };
    let json = serde_json::to_string(&sign_manifest(&manifest, key).unwrap()).unwrap();
    std::fs::write(dir.join(MANIFEST_ASSET), json).unwrap();
    std::fs::write(dir.join("release.txt"), tag).unwrap();
    staged
}

#[test]
fn a_signed_release_replaces_the_running_program() {
    let key = SigningKey::from_bytes(&[7; 32]);
    let public = hex(key.verifying_key().as_bytes());
    let keys = [public.as_str()];
    let root = std::env::temp_dir().join(format!("wb0-swap-{}", std::process::id()));
    let me = std::env::current_exe().unwrap();
    let old = me.with_extension("exe.old");
    let _ = std::fs::remove_file(&old);
    let mine = file_digest(&me).unwrap();

    // A file that does not match its manifest is refused before anything is touched.
    let bad = stage(&root.join("bad"), &new_program(), "v2.2.0", &key, Some("0".repeat(64)));
    assert!(install_staged(&bad, &me, &keys).is_err());
    assert_eq!(file_digest(&me).unwrap(), mine, "the running program was not touched");
    assert!(!old.exists());

    // A good release is installed, even though its own version (2.2.0 here) is not read.
    let good = stage(&root.join("good"), &new_program(), "v2.2.0", &key, None);
    let guard = PutBack { me: me.clone(), old: old.clone() };
    let held = install_staged(&good, &me, &keys).expect("the signed release is installed");
    assert_eq!(file_digest(&me).unwrap(), file_digest(&new_program()).unwrap());
    assert_eq!(file_digest(&old).unwrap(), mine, "the previous program is kept");
    drop(held);
    drop(guard);
    assert_eq!(file_digest(&me).unwrap(), mine);
    let _ = std::fs::remove_dir_all(&root);
}
