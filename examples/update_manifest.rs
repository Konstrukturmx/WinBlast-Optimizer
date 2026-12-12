//! Release tool for the signed update manifest (see `core::updater::UPDATE_KEYS`).
//!
//! ```text
//! cargo run --example update_manifest -- new-key <private key file>
//! cargo run --example update_manifest -- sign <private key file> <winblast0.exe> <version> <output folder>
//! ```
//! `new-key` prints the public key for `UPDATE_KEYS` and never overwrites a file. Keep private
//! keys outside the repository.

use ed25519_dalek::SigningKey;
use std::path::Path;
use winblast0::core::updater::{file_digest, hex, open_manifest, sign_manifest, UpdateManifest, MANIFEST_ASSET};

fn new_key(path: &Path) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    // Each version-4 UUID carries 122 bits of the system's random generator.
    let mut seed = Sha256::new();
    for _ in 0..8 {
        seed.update(uuid::Uuid::new_v4().as_bytes());
    }
    let key = SigningKey::from_bytes(&seed.finalize().into());
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    writeln!(file, "{}", hex(&key.to_bytes())).map_err(|e| e.to_string())?;
    println!("public key: {}", hex(key.verifying_key().as_bytes()));
    Ok(())
}

fn read_key(path: &Path) -> Result<SigningKey, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = text.trim();
    let bytes: Option<Vec<u8>> = (text.is_ascii() && text.len() == 64)
        .then(|| (0..32).map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()).collect())
        .flatten();
    let bytes: [u8; 32] = bytes.and_then(|b| b.try_into().ok()).ok_or("not a private key file")?;
    Ok(SigningKey::from_bytes(&bytes))
}

fn sign(key: &Path, exe: &Path, version: &str, out: &Path) -> Result<(), String> {
    let key = read_key(key)?;
    let (sha256, size) = file_digest(exe)?;
    let manifest = UpdateManifest { version: version.to_string(), sha256, size };
    let json = serde_json::to_string_pretty(&sign_manifest(&manifest, &key)?).map_err(|e| e.to_string())?;
    let public = hex(key.verifying_key().as_bytes());
    if open_manifest(&json, &[&public])? != manifest {
        return Err("the manifest could not be read back".into());
    }
    if !winblast0::core::updater::UPDATE_KEYS.contains(&public.as_str()) {
        println!("warning: {public} is not in UPDATE_KEYS of this source");
    }
    let file = out.join(MANIFEST_ASSET);
    std::fs::write(&file, json).map_err(|e| format!("{}: {e}", file.display()))?;
    println!("{}: {manifest:?}", file.display());
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["new-key", path] => new_key(Path::new(path)),
        ["sign", key, exe, version, out] => sign(Path::new(key), Path::new(exe), version, Path::new(out)),
        _ => Err("usage: new-key <file> | sign <key file> <exe> <version> <output folder>".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
