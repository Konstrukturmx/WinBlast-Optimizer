//! PawnIO driver access shared by every sensor reader (CPU, Super I/O, SMBus).
//!
//! PawnIO (<https://pawnio.eu>) is a signed kernel driver that runs small signed modules; the
//! modules WinBlast0 uses ship in `assets/pawnio` (LGPL-2.1). The driver itself is installed by
//! the official PawnIO setup (see [`crate::hardware::pawnio_setup`]).

/// State of the PawnIO route, for the hint in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverState {
    Ready,
    /// PawnIO is not installed.
    NotInstalled,
    /// Installed, but the driver could not be opened (WinBlast0 not elevated, or driver stopped).
    CannotOpen,
    /// No shipped module covers this processor.
    UnsupportedCpu,
}

type Hr = i32;
type OpenFn = unsafe extern "system" fn(*mut *mut core::ffi::c_void) -> Hr;
type LoadFn = unsafe extern "system" fn(*mut core::ffi::c_void, *const u8, usize) -> Hr;
type ExecFn = unsafe extern "system" fn(*mut core::ffi::c_void, *const u8, *const u64, usize, *mut u64, usize, *mut usize) -> Hr;
type CloseFn = unsafe extern "system" fn(*mut core::ffi::c_void) -> Hr;

pub(crate) struct PawnLib {
    open: OpenFn,
    load: LoadFn,
    exec: ExecFn,
    close: CloseFn,
}

/// PawnIO install folder from its uninstall key (the installer does not allow another path).
pub fn pawnio_dir() -> Option<std::path::PathBuf> {
    if let Some(loc) = uninstall_value("InstallLocation") {
        let p = std::path::PathBuf::from(loc);
        if p.join("PawnIOLib.dll").is_file() {
            return Some(p);
        }
    }
    let p = std::path::PathBuf::from(std::env::var_os("ProgramFiles")?).join("PawnIO");
    p.join("PawnIOLib.dll").is_file().then_some(p)
}

/// A text value of PawnIO's uninstall key (`InstallLocation`, `DisplayVersion`).
pub fn uninstall_value(name: &str) -> Option<String> {
    use windows::core::{w, HSTRING};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let mut buf = [0u16; 512];
    let mut size = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\PawnIO"),
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if rc.is_err() {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let v = String::from_utf16_lossy(&buf[..n]).trim().to_string();
    (!v.is_empty()).then_some(v)
}

/// True when PawnIO is installed on this PC.
pub fn pawnio_installed() -> bool {
    pawnio_dir().is_some()
}

/// The PawnIO user library, loaded on first success. A failed load is not remembered, so a
/// PawnIO installed while WinBlast0 runs is picked up at the next try.
pub(crate) fn pawn_lib() -> Option<&'static PawnLib> {
    static L: std::sync::OnceLock<PawnLib> = std::sync::OnceLock::new();
    if let Some(l) = L.get() {
        return Some(l);
    }
    let lib = load_lib()?;
    Some(L.get_or_init(|| lib))
}

fn load_lib() -> Option<PawnLib> {
    use windows::core::{HSTRING, PCSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};
    let path = pawnio_dir()?.join("PawnIOLib.dll");
    let m = unsafe { LoadLibraryExW(&HSTRING::from(path.as_os_str()), None, LOAD_WITH_ALTERED_SEARCH_PATH) }.ok()?;
    let get = |name: &'static [u8]| unsafe { GetProcAddress(m, PCSTR(name.as_ptr())) };
    // SAFETY: documented PawnIOLib.h signatures (STDAPICALLTYPE, HRESULT).
    unsafe {
        Some(PawnLib {
            open: std::mem::transmute::<unsafe extern "system" fn() -> isize, OpenFn>(get(b"pawnio_open\0")?),
            load: std::mem::transmute::<unsafe extern "system" fn() -> isize, LoadFn>(get(b"pawnio_load\0")?),
            exec: std::mem::transmute::<unsafe extern "system" fn() -> isize, ExecFn>(get(b"pawnio_execute\0")?),
            close: std::mem::transmute::<unsafe extern "system" fn() -> isize, CloseFn>(get(b"pawnio_close\0")?),
        })
    }
}

/// A PawnIO handle with one module loaded.
pub(crate) struct Module {
    lib: &'static PawnLib,
    h: *mut core::ffi::c_void,
}

// SAFETY: a PawnIO handle is a kernel file handle; calls on it are serialised by our Mutex.
unsafe impl Send for Module {}

impl Module {
    pub(crate) fn open(blob: &[u8]) -> std::result::Result<Self, DriverState> {
        let lib = pawn_lib().ok_or(DriverState::NotInstalled)?;
        let mut h = std::ptr::null_mut();
        if unsafe { (lib.open)(&mut h) } < 0 || h.is_null() {
            return Err(DriverState::CannotOpen);
        }
        let m = Module { lib, h };
        if unsafe { (lib.load)(h, blob.as_ptr(), blob.len()) } < 0 {
            // The module refuses CPUs it does not support.
            return Err(DriverState::UnsupportedCpu);
        }
        Ok(m)
    }

    pub(crate) fn exec(&self, name: &str, input: &[u64], out_n: usize) -> Option<Vec<u64>> {
        let mut cname = Vec::with_capacity(name.len() + 1);
        cname.extend_from_slice(name.as_bytes());
        cname.push(0);
        let mut out = vec![0u64; out_n];
        let mut got = 0usize;
        let hr = unsafe {
            (self.lib.exec)(self.h, cname.as_ptr(), input.as_ptr(), input.len(), out.as_mut_ptr(), out.len(), &mut got)
        };
        (hr >= 0 && got >= out_n).then_some(out)
    }

    pub(crate) fn one(&self, name: &str, input: &[u64]) -> Option<u64> {
        self.exec(name, input, 1).map(|o| o[0])
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        unsafe { (self.lib.close)(self.h) };
    }
}

/// A named mutex shared with other sensor tools (held until dropped).
pub(crate) struct NamedLock(windows::Win32::Foundation::HANDLE);

impl NamedLock {
    pub(crate) fn take(name: windows::core::PCWSTR, timeout_ms: u32) -> Option<Self> {
        use windows::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        let h = unsafe { CreateMutexW(None, false, name) }.ok()?;
        let w = unsafe { WaitForSingleObject(h, timeout_ms) };
        if w == WAIT_OBJECT_0 || w == WAIT_ABANDONED {
            Some(NamedLock(h))
        } else {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(h);
            }
            None
        }
    }
}

impl Drop for NamedLock {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Threading::ReleaseMutex(self.0);
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// The `Global\Access_PCI` mutex every sensor tool takes before PCI index/data accesses, so
/// two programs never interleave their register selects.
pub(crate) struct PciLock;

impl PciLock {
    pub(crate) fn take() -> Option<NamedLock> {
        NamedLock::take(windows::core::w!("Global\\Access_PCI"), 50)
    }
}

/// The `Global\Access_EC` mutex sensor tools take before embedded-controller port accesses.
pub(crate) struct EcLock;

impl EcLock {
    pub(crate) fn take() -> Option<NamedLock> {
        NamedLock::take(windows::core::w!("Global\\Access_EC"), 200)
    }
}

