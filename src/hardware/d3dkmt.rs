//! Graphics card temperature and fan speed from the Windows graphics kernel (the source Task
//! Manager uses). Works with every vendor; a value the driver leaves at 0 counts as not reported.

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AdapterInfo {
    handle: u32,
    luid_low: u32,
    luid_high: i32,
    sources: u32,
    precise: i32,
}

#[repr(C)]
struct EnumAdapters2 {
    count: u32,
    adapters: *mut AdapterInfo,
}

#[repr(C)]
struct QueryAdapterInfo {
    handle: u32,
    kind: u32,
    data: *mut std::ffi::c_void,
    size: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AdapterPerfData {
    physical_index: u32,
    memory_frequency: u64,
    max_memory_frequency: u64,
    max_memory_frequency_oc: u64,
    memory_bandwidth: u64,
    pcie_bandwidth: u64,
    fan_rpm: u32,
    power: u32,
    temperature: u32,
    power_state_override: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AdapterRegistryInfo {
    adapter: [u16; 260],
    bios: [u16; 260],
    dac: [u16; 260],
    chip: [u16; 260],
}

const KMTQAITYPE_ADAPTERREGISTRYINFO: u32 = 8;
const KMTQAITYPE_ADAPTERTYPE: u32 = 15;
const KMTQAITYPE_NODEPERFDATA: u32 = 61;
const KMTQAITYPE_ADAPTERPERFDATA: u32 = 62;

/// D3DKMT_NODE_PERFDATA (WDDM 2.4): clock of one engine of the adapter, in Hz.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct NodePerfData {
    node_ordinal: u32,
    physical_index: u32,
    frequency: u64,
    max_frequency: u64,
    max_frequency_oc: u64,
    voltage: u32,
    voltage_max: u32,
    voltage_max_oc: u32,
    max_transition_latency: u64,
}

#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTEnumAdapters2(args: *mut EnumAdapters2) -> i32;
    fn D3DKMTQueryAdapterInfo(args: *const QueryAdapterInfo) -> i32;
    fn D3DKMTCloseAdapter(handle: *const u32) -> i32;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Adapter {
    pub name: String,
    pub temp_c: Option<f32>,
    /// `None` = the driver reports no speed (which can also mean the fans stand still).
    pub fan_rpm: Option<u32>,
}

fn query<T: Copy>(handle: u32, kind: u32, mut value: T) -> Option<T> {
    let q = QueryAdapterInfo {
        handle,
        kind,
        data: std::ptr::addr_of_mut!(value).cast(),
        size: std::mem::size_of::<T>() as u32,
    };
    (unsafe { D3DKMTQueryAdapterInfo(&q) } >= 0).then_some(value)
}

/// Graphics clock of one adapter as its driver reports it to Windows.
#[derive(Debug, Clone, PartialEq)]
pub struct AdapterClock {
    pub name: String,
    pub mhz: f32,
    /// `None` = the driver reports no maximum.
    pub max_mhz: Option<f32>,
}

/// Hz to MHz; `None` for 0 (not reported) and for values no graphics chip runs at.
fn hz_to_mhz(hz: u64) -> Option<f32> {
    (50_000_000..=10_000_000_000).contains(&hz).then_some((hz / 1_000) as f32 / 1_000.0)
}

/// Clock of the first engine (node 0, the 3D engine on every driver seen so far) of each hardware
/// adapter whose driver reports one. Works with every vendor that implements WDDM 2.4 node data.
pub fn adapter_clocks() -> Vec<AdapterClock> {
    let mut out = Vec::new();
    for_each_hardware_adapter(|handle, name| {
        let node = query(handle, KMTQAITYPE_NODEPERFDATA, NodePerfData::default()).unwrap_or_default();
        if let Some(mhz) = hz_to_mhz(node.frequency) {
            out.push(AdapterClock { name: name.to_string(), mhz, max_mhz: hz_to_mhz(node.max_frequency) });
        }
    });
    out
}

/// Hardware graphics adapters with what their driver reports.
pub fn adapters() -> Vec<Adapter> {
    let mut out = Vec::new();
    for_each_hardware_adapter(|handle, name| {
        let perf = query(handle, KMTQAITYPE_ADAPTERPERFDATA, AdapterPerfData::default()).unwrap_or_default();
        out.push(Adapter {
            name: name.to_string(),
            temp_c: (perf.temperature > 0 && perf.temperature < 1300).then_some(perf.temperature as f32 / 10.0),
            fan_rpm: (perf.fan_rpm > 0 && perf.fan_rpm < 20_000).then_some(perf.fan_rpm),
        });
    });
    out
}

/// Call `each` with the handle and name of every hardware adapter that renders.
fn for_each_hardware_adapter(mut each: impl FnMut(u32, &str)) {
    let mut list = EnumAdapters2 { count: 0, adapters: std::ptr::null_mut() };
    if unsafe { D3DKMTEnumAdapters2(&mut list) } < 0 || list.count == 0 {
        return;
    }
    let mut infos = vec![AdapterInfo::default(); list.count.min(64) as usize + 4];
    list.count = infos.len() as u32;
    list.adapters = infos.as_mut_ptr();
    if unsafe { D3DKMTEnumAdapters2(&mut list) } < 0 {
        return;
    }
    for a in infos.iter().take(list.count as usize) {
        let kind = query(a.handle, KMTQAITYPE_ADAPTERTYPE, 0u32).unwrap_or(0);
        // Bit 0 = renders, bit 2 = software device.
        if kind & 1 != 0 && kind & 4 == 0 {
            let name = query(
                a.handle,
                KMTQAITYPE_ADAPTERREGISTRYINFO,
                AdapterRegistryInfo { adapter: [0; 260], bios: [0; 260], dac: [0; 260], chip: [0; 260] },
            )
            .map(|r| {
                let n = r.adapter.iter().position(|&c| c == 0).unwrap_or(260);
                String::from_utf16_lossy(&r.adapter[..n])
            })
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "GPU".into());
            each(a.handle, &name);
        }
        unsafe { D3DKMTCloseAdapter(&a.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_the_windows_sdk() {
        assert_eq!(std::mem::size_of::<AdapterInfo>(), 20);
        assert_eq!(std::mem::offset_of!(AdapterPerfData, fan_rpm), 48);
        assert_eq!(std::mem::size_of::<AdapterPerfData>(), 64);
        assert_eq!(std::mem::offset_of!(NodePerfData, frequency), 8);
        assert_eq!(std::mem::offset_of!(NodePerfData, voltage), 32);
        assert_eq!(std::mem::size_of::<NodePerfData>(), 56);
    }

    #[test]
    fn clock_conversion_rejects_unreported_and_impossible_values() {
        assert_eq!(hz_to_mhz(2_520_000_000), Some(2520.0));
        assert_eq!(hz_to_mhz(0), None);
        assert_eq!(hz_to_mhz(1_000), None);
        assert_eq!(hz_to_mhz(u64::MAX), None);
    }

    #[test]
    fn adapter_clocks_never_invent_values() {
        for c in adapter_clocks() {
            println!("{c:?}");
            assert!(c.mhz >= 50.0 && c.mhz <= 10_000.0);
            assert!(c.max_mhz.is_none_or(|m| m >= 50.0));
        }
    }

    #[test]
    fn reading_never_invents_values() {
        for a in adapters() {
            println!("{a:?}");
            assert!(!a.name.is_empty());
            assert!(a.temp_c.is_none_or(|t| t > 0.0 && t < 130.0));
            assert!(a.fan_rpm.is_none_or(|r| r > 0));
        }
    }
}
