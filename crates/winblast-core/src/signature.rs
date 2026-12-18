//! Authenticode signature of a program file, read with `WinVerifyTrust`.
//!
//! WinBlast0 is signed with its own certificate, so Windows reports "the root is not trusted" for
//! it. Only that one result is acceptable next to "trusted", and only together with the pinned
//! certificate: a changed file, a forged signature or a certificate the user has blocked all have
//! other results. (`Get-AuthenticodeSignature` puts several of them under `UnknownError`.)

use std::path::Path;

/// What Windows says about the signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Intact, and the certificate leads to a root this PC trusts.
    Trusted,
    /// Intact, but the root is not one this PC knows (a self-signed certificate).
    UnknownRoot,
    /// Not signed, changed after signing, forged, expired, blocked … (the Windows code).
    Bad(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub verdict: Verdict,
    /// SHA-1 thumbprint of the signing certificate, upper case; empty when there is none.
    pub thumbprint: String,
    /// Simple display name of the signing certificate's subject; empty when there is none.
    pub signer: String,
}

impl Signature {
    /// The file is as its signer left it.
    pub fn is_intact(&self) -> bool {
        !matches!(self.verdict, Verdict::Bad(_)) && !self.thumbprint.is_empty()
    }

    /// Intact and made with the certificate `pinned`.
    pub fn is_by(&self, pinned: &str) -> bool {
        self.is_intact() && self.thumbprint.eq_ignore_ascii_case(pinned)
    }

    /// Intact, trusted by this PC and signed by a certificate whose subject name is `name`
    /// (ASCII case ignored). For third-party files whose certificate is renewed over time.
    pub fn is_trusted_from(&self, name: &str) -> bool {
        self.verdict == Verdict::Trusted
            && !self.thumbprint.is_empty()
            && !name.trim().is_empty()
            && self.signer.trim().eq_ignore_ascii_case(name.trim())
    }

    /// For error messages.
    pub fn describe(&self) -> String {
        let verdict = match self.verdict {
            Verdict::Trusted => "trusted".to_string(),
            Verdict::UnknownRoot => "intact".to_string(),
            Verdict::Bad(0x800B_0100) => "not signed".to_string(),
            Verdict::Bad(0x8009_6010) => "changed after signing".to_string(),
            Verdict::Bad(CERT_E_CHAINING) => "a certificate is missing and could not be downloaded".to_string(),
            Verdict::Bad(code) => format!("error 0x{code:08X}"),
        };
        let signer = if self.thumbprint.is_empty() { "none" } else { &self.thumbprint };
        format!("signature: {verdict}, signer: {signer}")
    }
}

/// `CERT_E_CHAINING`: a certificate between the signer and its root is not on this PC.
const CERT_E_CHAINING: u32 = 0x800B_010A;

/// Read and check the signature of `path`.
///
/// Windows keeps few root certificates and fetches the others when they are first needed. So only
/// when one is missing, the check is repeated with that allowed. WinBlast0's own certificate never
/// needs it, and the start-up checks stay offline.
pub fn read(path: &Path) -> Signature {
    read_with(path, verify)
}

fn read_with(path: &Path, verify: impl Fn(&Path, bool) -> Signature) -> Signature {
    let offline = verify(path, false);
    if offline.verdict == Verdict::Bad(CERT_E_CHAINING) {
        tracing::info!("{}: a certificate is missing on this PC; asking Windows to fetch it", path.display());
        return verify(path, true);
    }
    offline
}

/// One check; `online` lets Windows fetch missing certificates.
fn verify(path: &Path, online: bool) -> Signature {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Security::WinTrust::{
        WTHelperProvDataFromStateData, WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA,
        WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_DISABLE_MD2_MD4,
        WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    };
    const CERT_E_UNTRUSTEDROOT: u32 = 0x800B_0109;

    let name = HSTRING::from(path.as_os_str());
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: if online { WTD_DISABLE_MD2_MD4 } else { WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_DISABLE_MD2_MD4 },
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let no_window = HWND(-1isize as *mut _);
    // SAFETY: every structure lives until the closing call, which frees the state the signer was
    // read from; the signer is read before that.
    unsafe {
        let code = WinVerifyTrust(no_window, &mut action, (&raw mut data).cast()) as u32;
        let provider = WTHelperProvDataFromStateData(data.hWVTStateData);
        let thumbprint = signer_thumbprint(provider).unwrap_or_default();
        let signer = signer_name(provider).unwrap_or_default();
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(no_window, &mut action, (&raw mut data).cast());
        let verdict = match code {
            0 => Verdict::Trusted,
            CERT_E_UNTRUSTEDROOT => Verdict::UnknownRoot,
            code => Verdict::Bad(code),
        };
        Signature { verdict, thumbprint, signer }
    }
}

/// # Safety
/// `provider` is null or the state of a `WinVerifyTrust` call that was not closed yet.
unsafe fn signer_name(provider: *mut windows::Win32::Security::WinTrust::CRYPT_PROVIDER_DATA) -> Option<String> {
    use windows::Win32::Security::Cryptography::{CertGetNameStringW, CERT_NAME_SIMPLE_DISPLAY_TYPE};
    use windows::Win32::Security::WinTrust::{WTHelperGetProvCertFromChain, WTHelperGetProvSignerFromChain};
    if provider.is_null() {
        return None;
    }
    let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0);
    if signer.is_null() {
        return None;
    }
    let cert = WTHelperGetProvCertFromChain(signer, 0);
    if cert.is_null() || (*cert).pCert.is_null() {
        return None;
    }
    let mut buf = [0u16; 256];
    let n = CertGetNameStringW((*cert).pCert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut buf)) as usize;
    // n counts the closing zero; 1 means an empty name.
    (n > 1).then(|| String::from_utf16_lossy(&buf[..n - 1]))
}

/// # Safety
/// `provider` is null or the state of a `WinVerifyTrust` call that was not closed yet.
unsafe fn signer_thumbprint(
    provider: *mut windows::Win32::Security::WinTrust::CRYPT_PROVIDER_DATA,
) -> Option<String> {
    use windows::Win32::Security::Cryptography::{CertGetCertificateContextProperty, CERT_SHA1_HASH_PROP_ID};
    use windows::Win32::Security::WinTrust::{WTHelperGetProvCertFromChain, WTHelperGetProvSignerFromChain};
    if provider.is_null() {
        return None;
    }
    let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0);
    if signer.is_null() {
        return None;
    }
    let cert = WTHelperGetProvCertFromChain(signer, 0);
    if cert.is_null() || (*cert).pCert.is_null() {
        return None;
    }
    let mut hash = [0u8; 20];
    let mut len = hash.len() as u32;
    CertGetCertificateContextProperty((*cert).pCert, CERT_SHA1_HASH_PROP_ID, Some(hash.as_mut_ptr().cast()), &mut len)
        .ok()?;
    (len == 20).then(|| hash.iter().map(|b| format!("{b:02X}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_publisher_name_counts_only_on_a_trusted_signature() {
        let sig = |verdict, signer: &str| Signature { verdict, thumbprint: "AB".into(), signer: signer.into() };
        assert!(sig(Verdict::Trusted, "namazso").is_trusted_from("namazso"));
        assert!(sig(Verdict::Trusted, "NAMAZSO").is_trusted_from("namazso"));
        assert!(!sig(Verdict::UnknownRoot, "namazso").is_trusted_from("namazso"), "self-signed look-alike");
        assert!(!sig(Verdict::Bad(0x8009_6010), "namazso").is_trusted_from("namazso"));
        assert!(!sig(Verdict::Trusted, "namazso evil").is_trusted_from("namazso"));
        assert!(!sig(Verdict::Trusted, "").is_trusted_from(""));
    }

    #[test]
    fn only_intact_signatures_of_the_pinned_certificate_count() {
        let pin = "070A70E017B5BB8F7A345688C82D8A578DAC404D";
        let sig = |verdict, thumb: &str| Signature { verdict, thumbprint: thumb.into(), signer: String::new() };
        assert!(sig(Verdict::Trusted, pin).is_by(pin));
        assert!(sig(Verdict::UnknownRoot, &pin.to_lowercase()).is_by(pin), "self-signed");
        for bad in [0x800B_0100, 0x8009_6010, 0x800B_0111, 0x800B_0101, 0x8009_6004] {
            assert!(!sig(Verdict::Bad(bad), pin).is_by(pin), "{bad:08X}");
        }
        assert!(!sig(Verdict::Trusted, "").is_by(""), "no certificate");
        assert!(!sig(Verdict::Trusted, &"0".repeat(40)).is_by(pin), "other signer");
    }

    /// A clean Windows lacks most roots (PawnIO's, for one) until something asks for them.
    #[test]
    fn only_a_missing_certificate_is_looked_up_online() {
        let sig = |verdict| Signature { verdict, thumbprint: "AB".into(), signer: String::new() };
        let run = |first: Verdict, then: Verdict| {
            let calls = std::cell::RefCell::new(Vec::new());
            let got = read_with(Path::new("x.exe"), |_, online| {
                calls.borrow_mut().push(online);
                sig(if online { then } else { first })
            });
            (got.verdict, calls.into_inner())
        };
        let missing = Verdict::Bad(CERT_E_CHAINING);
        assert_eq!(run(missing, Verdict::Trusted), (Verdict::Trusted, vec![false, true]));
        assert_eq!(run(missing, missing), (missing, vec![false, true]), "offline PC: still refused");
        for other in [Verdict::Trusted, Verdict::UnknownRoot, Verdict::Bad(0x8009_6010)] {
            assert_eq!(run(other, Verdict::Trusted), (other, vec![false]));
        }
    }

    #[test]
    fn changed_and_unsigned_programs_are_seen() {
        // Signed by namazso.eu; part of this repository.
        let setup = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("assets/pawnio/PawnIO_setup.exe");
        let good = read(&setup);
        assert!(good.is_intact(), "{good:?}");
        assert_eq!(good.thumbprint.len(), 40);

        let bytes = std::fs::read(&setup).unwrap();
        let copy = std::env::temp_dir().join(format!("wb0-sig-{}.exe", std::process::id()));
        let with = |at: usize| {
            let mut b = bytes.clone();
            b[at] ^= 1;
            std::fs::write(&copy, b).unwrap();
            read(&copy)
        };
        // One bit in the program, then one in every part of the signature block that is signed
        // or is a signature: never intact.
        let changed = with(bytes.len() / 3);
        assert_eq!(changed.verdict, Verdict::Bad(0x8009_6010), "{changed:?}");
        std::fs::write(&copy, b"MZ not a real program").unwrap();
        let unsigned = read(&copy);
        assert!(!unsigned.is_intact() && unsigned.thumbprint.is_empty(), "{unsigned:?}");
        std::fs::remove_file(&copy).unwrap();
        assert!(!read(&copy).is_intact(), "no such file");
    }

    /// The case `Get-AuthenticodeSignature` could hide: the real release certificate in the
    /// file, but a signature value that does not fit it.
    #[test]
    #[ignore = "needs a signed release: set WINBLAST_SIGNED_EXE"]
    fn forged_signature_with_the_release_certificate() {
        let pin = crate::updater::RELEASE_SIGNER_THUMBPRINT;
        let exe = std::path::PathBuf::from(std::env::var_os("WINBLAST_SIGNED_EXE").expect("WINBLAST_SIGNED_EXE"));
        assert!(read(&exe).is_by(pin), "{:?}", read(&exe));
        let bytes = std::fs::read(&exe).unwrap();
        // The security directory: entry 4 of the PE32+ data directories.
        let pe = u32::from_le_bytes(bytes[0x3C..0x40].try_into().unwrap()) as usize;
        let dir = pe + 24 + 112 + 4 * 8;
        let start = u32::from_le_bytes(bytes[dir..dir + 4].try_into().unwrap()) as usize;
        let size = u32::from_le_bytes(bytes[dir + 4..dir + 8].try_into().unwrap()) as usize;
        let copy = std::env::temp_dir().join(format!("wb0-forged-{}.exe", std::process::id()));
        let mut seen = std::collections::BTreeMap::new();
        for step in 0..60 {
            let at = start + 8 + (size - 8) * step / 60;
            let mut b = bytes.clone();
            b[at] ^= 0x55;
            std::fs::write(&copy, &b).unwrap();
            let sig = read(&copy);
            *seen.entry(format!("{:?} by release: {}", sig.verdict, sig.is_by(pin))).or_insert(0) += 1;
            // Accepted only where the byte is not part of what is signed (the time stamp, spare
            // bytes): the program itself is then still exactly the signed one.
            if sig.is_by(pin) {
                println!("still accepted with byte {} of {size} changed", at - start);
            }
        }
        std::fs::remove_file(&copy).unwrap();
        println!("{seen:#?}");
        assert!(seen.keys().any(|k| k.contains("Bad")), "a changed signature is refused");
    }
}
