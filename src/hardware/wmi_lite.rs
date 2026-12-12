//! Minimal in-process WMI reader (no PowerShell process per query). Read-only use.

use windows::core::{w, Interface, BSTR, IUnknown, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::{VariantChangeType, VARIANT, VAR_CHANGE_FLAGS, VT_BSTR};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_CONNECT_USE_MAX_WAIT, WBEM_FLAG_NONSYSTEM_ONLY,
    WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
};

/// Longest wait for the next result row.
const ROW_TIMEOUT_MS: i32 = 4_000;
const MAX_ROWS: usize = 256;

/// COM on this thread; `owned` = we initialised it and must uninitialise it.
struct Com {
    owned: bool,
}

impl Com {
    fn new() -> Option<Self> {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() {
            // S_OK and S_FALSE (already initialised) both need a matching uninitialise.
            return Some(Com { owned: true });
        }
        // The thread already runs COM in another apartment (e.g. a UI thread): usable as is,
        // but the uninitialise belongs to whoever set it up.
        (hr == windows::Win32::Foundation::RPC_E_CHANGED_MODE).then_some(Com { owned: false })
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.owned {
            unsafe { CoUninitialize() }
        }
    }
}

/// Connection to one WMI namespace. Stays on the thread that made it.
pub struct Wmi {
    // Declared before the COM guard: released before COM is uninitialized.
    services: IWbemServices,
    _com: Com,
}

fn text(v: &VARIANT) -> Option<String> {
    let mut t = VARIANT::default();
    unsafe { VariantChangeType(&mut t, v, VAR_CHANGE_FLAGS(0), VT_BSTR) }.ok()?;
    // SAFETY: the conversion succeeded, so the value is a BSTR owned by `t`.
    Some(unsafe { t.Anonymous.Anonymous.Anonymous.bstrVal.to_string() })
}

fn property(o: &IWbemClassObject, name: &str) -> Option<String> {
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let mut v = VARIANT::default();
    unsafe { o.Get(PCWSTR(wide.as_ptr()), 0, &mut v, None, None) }.ok()?;
    text(&v)
}

impl Wmi {
    /// `None` when the namespace does not exist or access is denied.
    pub fn connect(namespace: &str) -> Option<Self> {
        let com = Com::new()?;
        let locator: IWbemLocator = unsafe { CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) }.ok()?;
        let empty = BSTR::new();
        let services = unsafe {
            locator.ConnectServer(
                &BSTR::from(namespace),
                &empty,
                &empty,
                &empty,
                WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
                &empty,
                None,
            )
        }
        .ok()?;
        unsafe {
            CoSetProxyBlanket(
                &services,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                PCWSTR::null(),
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )
        }
        .ok()?;
        Some(Self { services, _com: com })
    }

    fn objects(&self, wql: &str) -> Option<Vec<IWbemClassObject>> {
        let rows = unsafe {
            self.services.ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from(wql),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
        }
        .ok()?;
        let mut out = Vec::new();
        while out.len() < MAX_ROWS {
            let mut row = [None];
            let mut n = 0u32;
            let rc = unsafe { rows.Next(ROW_TIMEOUT_MS, &mut row, &mut n) };
            if rc.is_err() {
                return None;
            }
            match row[0].take() {
                Some(o) if n == 1 => out.push(o),
                _ => break,
            }
        }
        Some(out)
    }

    /// Rows of a query with the wanted properties as text (`None` = empty). `None` when the query
    /// fails, e.g. because the class does not exist.
    pub fn query(&self, wql: &str, properties: &[&str]) -> Option<Vec<Vec<Option<String>>>> {
        Some(
            self.objects(wql)?
                .iter()
                .map(|o| properties.iter().map(|p| property(o, p)).collect())
                .collect(),
        )
    }

    /// Call a method of the first instance of `class` and return one output parameter as text.
    pub fn call(&self, class: &str, method: &str, args: &[(&str, i32)], out: &str) -> Option<String> {
        let args: Vec<(&str, Arg)> = args.iter().map(|(n, v)| (*n, Arg::I32(*v))).collect();
        self.invoke(class, method, &args)?.text(out)
    }

    /// Names of a method's input parameters, in declaration order.
    pub fn inputs(&self, class: &str, method: &str) -> Option<Vec<String>> {
        Some(self.signature(class, method)?.map(|s| names(&s)).unwrap_or_default())
    }

    /// The method's input signature (`Some(None)` = the method takes no input).
    fn signature(&self, class: &str, method: &str) -> Option<Option<IWbemClassObject>> {
        let mut definition = None;
        unsafe {
            self.services.GetObject(&BSTR::from(class), Default::default(), None, Some(&mut definition), None)
        }
        .ok()?;
        let wide: Vec<u16> = method.encode_utf16().chain(Some(0)).collect();
        let mut signature = None;
        unsafe {
            definition?.GetMethod(PCWSTR(wide.as_ptr()), 0, &mut signature, std::ptr::null_mut()).ok()?;
        }
        Some(signature)
    }

    /// Call a method of the first instance of `class`. An empty argument name means the first
    /// input parameter (some firmware names it differently from model to model).
    pub fn invoke(&self, class: &str, method: &str, args: &[(&str, Arg)]) -> Option<Output> {
        let instance = self.objects(&format!("SELECT * FROM {class}"))?.into_iter().next()?;
        let path = property(&instance, "__RELPATH")?;
        let signature = self.signature(class, method)?;
        let first = signature.as_ref().and_then(|s| names(s).into_iter().next());
        let input = match &signature {
            Some(s) => Some(unsafe { s.SpawnInstance(0) }.ok()?),
            None if args.is_empty() => None,
            None => return None, // arguments for a method that takes none
        };
        for (name, value) in args {
            let input = input.as_ref()?;
            let name = if name.is_empty() { first.clone()? } else { (*name).to_string() };
            let value = match value {
                Arg::I32(v) => VARIANT::from(*v),
                // WMI carries 64-bit integers as decimal text.
                Arg::U64(v) => VARIANT::from(v.to_string().as_str()),
                Arg::Package(class, bytes) => VARIANT::from(IUnknown::from(self.package(class, bytes)?)),
            };
            let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
            unsafe { input.Put(PCWSTR(wide.as_ptr()), 0, &value, 0) }.ok()?;
        }
        let mut result = None;
        unsafe {
            self.services.ExecMethod(
                &BSTR::from(path.as_str()),
                &BSTR::from(method),
                Default::default(),
                None,
                input.as_ref(),
                Some(&mut result),
                None,
            )
        }
        .ok()?;
        result.map(Output)
    }

    /// An instance of a byte-package class (`uint8 Bytes[n]`), as firmware methods take them.
    fn package(&self, class: &str, bytes: &[u8]) -> Option<IWbemClassObject> {
        let mut definition = None;
        unsafe {
            self.services.GetObject(&BSTR::from(class), Default::default(), None, Some(&mut definition), None)
        }
        .ok()?;
        let object = unsafe { definition?.SpawnInstance(0) }.ok()?;
        let value = byte_array(bytes)?;
        unsafe { object.Put(w!("Bytes"), 0, &value, 0) }.ok()?;
        Some(object)
    }
}

/// Argument of a WMI method call.
pub enum Arg<'a> {
    I32(i32),
    U64(u64),
    /// Embedded byte-package object: (class name, bytes).
    Package(&'a str, &'a [u8]),
}

/// Output parameters of a WMI method call.
pub struct Output(IWbemClassObject);

impl Output {
    /// One output parameter as text.
    pub fn text(&self, name: &str) -> Option<String> {
        property(&self.0, name)
    }

    /// Output parameter names except the method's return value.
    pub fn names(&self) -> Vec<String> {
        names(&self.0).into_iter().filter(|n| !n.eq_ignore_ascii_case("ReturnValue")).collect()
    }

    /// The `Bytes` of an embedded byte-package output parameter.
    pub fn package(&self, name: &str) -> Option<Vec<u8>> {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let mut v = VARIANT::default();
        unsafe { self.0.Get(PCWSTR(wide.as_ptr()), 0, &mut v, None, None) }.ok()?;
        let object: IWbemClassObject = IUnknown::try_from(&v).ok()?.cast().ok()?;
        let mut bytes = VARIANT::default();
        unsafe { object.Get(w!("Bytes"), 0, &mut bytes, None, None) }.ok()?;
        read_byte_array(&bytes)
    }
}

/// Non-system property names of an object, in order.
fn names(o: &IWbemClassObject) -> Vec<String> {
    let mut out = Vec::new();
    if unsafe { o.BeginEnumeration(WBEM_FLAG_NONSYSTEM_ONLY.0) }.is_err() {
        return out;
    }
    loop {
        let mut name = BSTR::new();
        if unsafe { o.Next(0, &mut name, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) }.is_err()
            || name.is_empty()
        {
            break;
        }
        out.push(name.to_string());
        if out.len() >= 64 {
            break;
        }
    }
    let _ = unsafe { o.EndEnumeration() };
    out
}

/// `VT_ARRAY | VT_UI1` variant holding a copy of `bytes`.
fn byte_array(bytes: &[u8]) -> Option<VARIANT> {
    use std::mem::ManuallyDrop;
    use windows::Win32::System::Ole::{SafeArrayAccessData, SafeArrayCreateVector, SafeArrayDestroy, SafeArrayUnaccessData};
    use windows::Win32::System::Variant::{VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_ARRAY, VT_UI1};
    let n = u32::try_from(bytes.len()).ok()?;
    let array = unsafe { SafeArrayCreateVector(VT_UI1, 0, n) };
    if array.is_null() {
        return None;
    }
    let mut data = std::ptr::null_mut();
    if unsafe { SafeArrayAccessData(array, &mut data) }.is_err() {
        let _ = unsafe { SafeArrayDestroy(array) };
        return None;
    }
    // SAFETY: the array holds `n` bytes and is locked until the unaccess below.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), data.cast::<u8>(), bytes.len());
        let _ = SafeArrayUnaccessData(array);
    }
    // The variant owns the array from here: dropping it clears (destroys) the array.
    Some(VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt: VT_ARRAY | VT_UI1,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: VARIANT_0_0_0 { parray: array },
            }),
        },
    })
}

/// Bytes of a `VT_ARRAY | VT_UI1` variant (`None` for any other type).
fn read_byte_array(v: &VARIANT) -> Option<Vec<u8>> {
    use windows::Win32::System::Ole::{SafeArrayAccessData, SafeArrayGetLBound, SafeArrayGetUBound, SafeArrayUnaccessData};
    use windows::Win32::System::Variant::{VT_ARRAY, VT_UI1};
    if v.vt() != (VT_ARRAY | VT_UI1) {
        return None;
    }
    // SAFETY: the type was checked, so the union holds a SAFEARRAY of bytes owned by `v`.
    let array = unsafe { v.Anonymous.Anonymous.Anonymous.parray };
    if array.is_null() {
        return None;
    }
    let (lo, hi) = unsafe { (SafeArrayGetLBound(array, 1).ok()?, SafeArrayGetUBound(array, 1).ok()?) };
    let n = usize::try_from(i64::from(hi) - i64::from(lo) + 1).ok()?.min(4096);
    let mut data = std::ptr::null_mut();
    unsafe { SafeArrayAccessData(array, &mut data) }.ok()?;
    // SAFETY: locked array of at least `n` bytes.
    let out = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), n).to_vec() };
    let _ = unsafe { SafeArrayUnaccessData(array) };
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_packages_round_trip() {
        let bytes: Vec<u8> = (0..32).map(|i| i * 7).collect();
        let v = byte_array(&bytes).unwrap();
        assert_eq!(read_byte_array(&v), Some(bytes));
        assert_eq!(read_byte_array(&byte_array(&[]).unwrap()), Some(Vec::new()));
        assert_eq!(read_byte_array(&VARIANT::from(5i32)), None);
    }

    #[test]
    fn reads_the_operating_system_and_survives_missing_classes() {
        // Read-only and present on every Windows; run on its own thread (COM apartment).
        std::thread::spawn(|| {
            assert!(Wmi::connect(r"root\no_such_namespace_winblast").is_none());
            let Some(w) = Wmi::connect(r"root\cimv2") else { return };
            let rows = w.query("SELECT Version FROM Win32_OperatingSystem", &["Version", "NoSuchProperty"]).unwrap();
            assert_eq!(rows.len(), 1);
            assert!(rows[0][0].as_deref().unwrap_or("").starts_with("10."), "{rows:?}");
            assert_eq!(rows[0][1], None);
            assert!(w.query("SELECT * FROM Win32_NoSuchClassWinBlast", &["Name"]).is_none());
            assert!(w.call("Win32_NoSuchClassWinBlast", "X", &[], "Y").is_none());
            // Method signatures are read in declaration order (first input = unnamed argument).
            let inputs = w.inputs("Win32_Process", "Create").unwrap();
            assert_eq!(inputs.first().map(String::as_str), Some("CommandLine"), "{inputs:?}");
            assert!(w.inputs("Win32_Process", "NoSuchMethod").is_none());
            // A read-only method call: output names without the return value.
            let out = w.invoke("Win32_Process", "GetOwner", &[]).unwrap();
            let names = out.names();
            assert!(names.iter().any(|n| n == "User") && !names.iter().any(|n| n == "ReturnValue"), "{names:?}");
            assert!(out.text("ReturnValue").is_some());
        })
        .join()
        .unwrap();
    }
}
