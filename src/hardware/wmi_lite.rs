//! Minimal in-process WMI reader (no PowerShell process per query). Read-only use.

use windows::core::{BSTR, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::{VariantChangeType, VARIANT, VAR_CHANGE_FLAGS, VT_BSTR};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_CONNECT_USE_MAX_WAIT,
    WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
};

/// Longest wait for the next result row.
const ROW_TIMEOUT_MS: i32 = 4_000;
const MAX_ROWS: usize = 256;

struct Com;

impl Com {
    fn new() -> Option<Self> {
        // S_FALSE (already initialized) also needs a matching uninitialize.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok().then_some(Com)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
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
        let instance = self.objects(&format!("SELECT * FROM {class}"))?.into_iter().next()?;
        let path = property(&instance, "__RELPATH")?;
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
        let input = unsafe { signature?.SpawnInstance(0) }.ok()?;
        for (name, value) in args {
            let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
            unsafe { input.Put(PCWSTR(wide.as_ptr()), 0, &VARIANT::from(*value), 0) }.ok()?;
        }
        let mut result = None;
        unsafe {
            self.services.ExecMethod(
                &BSTR::from(path.as_str()),
                &BSTR::from(method),
                Default::default(),
                None,
                &input,
                Some(&mut result),
                None,
            )
        }
        .ok()?;
        property(&result?, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        })
        .join()
        .unwrap();
    }
}
