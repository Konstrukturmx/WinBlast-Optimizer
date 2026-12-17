//! CPU vendor, topology, and hybrid core detection.
//!
//! Uses Win32 `GetLogicalProcessorInformationEx(RelationProcessorCore, ...)`
//! (`EfficiencyClass`) alongside `raw_cpuid` and `sysinfo` to detect processor capabilities.

use raw_cpuid::CpuId;
use sysinfo::System;

/// Win32 hardware core topology parsed from `RelationProcessorCore`.
#[derive(Debug, Clone)]
pub(crate) struct Win32CoreTopology {
    pub physical_cores: usize,
    pub has_hybrid: bool,
    pub p_core_count: usize,
    pub e_core_count: usize,
    /// Per-logical-processor label (`"P-Core"`, `"E-Core"`, or `"Core"`).
    pub logical_core_types: Vec<&'static str>,
}

/// Pure helper mapping `(efficiency_class, logical_indices)` records into `Win32CoreTopology`.
fn classify_efficiency_records(
    records: &[(u8, Vec<usize>)],
    total_logical_hint: usize,
) -> Option<Win32CoreTopology> {
    if records.is_empty() {
        return None;
    }

    let min_eff = records.iter().map(|(e, _)| *e).min().unwrap_or(0);
    let max_eff = records.iter().map(|(e, _)| *e).max().unwrap_or(0);
    let has_hybrid = max_eff > min_eff;

    let mut max_logical_idx = total_logical_hint;
    for (_, indices) in records {
        if let Some(&m) = indices.iter().max() {
            max_logical_idx = max_logical_idx.max(m + 1);
        }
    }

    let mut logical_core_types = vec!["Core"; max_logical_idx];
    let mut p_core_count = 0usize;
    let mut e_core_count = 0usize;

    for (eff, indices) in records {
        let label = if has_hybrid {
            if *eff == max_eff {
                p_core_count += 1;
                "P-Core"
            } else {
                e_core_count += 1;
                "E-Core"
            }
        } else {
            "Core"
        };
        for &idx in indices {
            if idx < logical_core_types.len() {
                logical_core_types[idx] = label;
            }
        }
    }

    Some(Win32CoreTopology {
        physical_cores: records.len(),
        has_hybrid,
        p_core_count,
        e_core_count,
        logical_core_types,
    })
}

/// Query exact per-core `EfficiencyClass` topology via Win32 `GetLogicalProcessorInformationEx`.
pub(crate) fn query_win32_core_topology(total_logical_hint: usize) -> Option<Win32CoreTopology> {
    use windows::Win32::System::SystemInformation::{
        GetLogicalProcessorInformationEx, RelationProcessorCore, GROUP_AFFINITY,
        PROCESSOR_RELATIONSHIP, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
    };
    use windows::Win32::System::Threading::{
        GetActiveProcessorCount, GetActiveProcessorGroupCount,
    };

    let mut len = 0u32;
    let _ = unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut len) };
    if len == 0 {
        return None;
    }

    // u64 storage: the records hold pointer-sized fields and must be 8-byte aligned.
    let mut words = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: the u64 buffer viewed as bytes, same length, lives as long as `words`.
    let buf: &mut [u8] = unsafe { std::slice::from_raw_parts_mut(words.as_mut_ptr().cast::<u8>(), words.len() * 8) };
    if unsafe {
        GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            Some(
                buf.as_mut_ptr()
                    .cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>(),
            ),
            &mut len,
        )
    }
    .is_err()
    {
        return None;
    }

    let group_count = unsafe { GetActiveProcessorGroupCount() } as usize;
    let mut group_bases = Vec::with_capacity(group_count.max(1));
    let mut running_base = 0usize;
    for g in 0..group_count {
        group_bases.push(running_base);
        running_base += unsafe { GetActiveProcessorCount(g as u16) } as usize;
    }

    let valid_len = (len as usize).min(buf.len());
    let mut offset = 0usize;
    let mut records: Vec<(u8, Vec<usize>)> = Vec::new();
    let processor_offset = std::mem::offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Anonymous);
    let min_proc_record_size = processor_offset + std::mem::size_of::<PROCESSOR_RELATIONSHIP>();

    while offset + 8 <= valid_len {
        let ptr =
            unsafe { buf.as_ptr().add(offset) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX };
        let rel = unsafe { (*ptr).Relationship };
        let size = unsafe { (*ptr).Size } as usize;
        if size < 8 || offset + size > valid_len {
            break;
        }
        if rel == RelationProcessorCore && size >= min_proc_record_size {
            let proc_rel = unsafe { &(*ptr).Anonymous.Processor };
            let g_cnt = proc_rel.GroupCount as usize;
            let needed_size = min_proc_record_size
                + g_cnt.saturating_sub(1) * std::mem::size_of::<GROUP_AFFINITY>();
            if size >= needed_size && g_cnt > 0 {
                let masks =
                    unsafe { std::slice::from_raw_parts(proc_rel.GroupMask.as_ptr(), g_cnt) };
                let mut logical_indices = Vec::new();
                for ga in masks {
                    let base = group_bases.get(ga.Group as usize).copied().unwrap_or(0);
                    let mut mask = ga.Mask;
                    while mask != 0 {
                        let bit = mask.trailing_zeros() as usize;
                        logical_indices.push(base + bit);
                        mask &= mask - 1;
                    }
                }
                records.push((proc_rel.EfficiencyClass, logical_indices));
            }
        }
        offset += size;
    }

    classify_efficiency_records(&records, total_logical_hint.max(running_base))
}

/// Detected CPU information.
#[derive(Debug, Clone)]
pub struct CpuInfo {
    /// CPU vendor string (e.g., "GenuineIntel", "AuthenticAMD").
    pub vendor: String,
    /// Full model name (e.g., "13th Gen Intel(R) Core(TM) i9-13900K").
    pub model_name: String,
    /// Number of physical cores.
    pub physical_cores: usize,
    /// Number of logical processors (includes hyper-threads).
    pub logical_cores: usize,
    /// Whether the CPU has a hybrid topology (P-cores + E-cores).
    pub has_hybrid_topology: bool,
    /// Number of performance cores (0 if not hybrid or unknown).
    pub p_core_count: usize,
    /// Number of efficiency cores (0 if not hybrid or unknown).
    pub e_core_count: usize,
}

impl CpuInfo {
    /// Detect the CPU in this system.
    pub fn detect() -> Self {
        let cpuid = CpuId::new();

        let vendor = cpuid
            .get_vendor_info()
            .map(|v| v.as_str().to_string())
            .unwrap_or_else(|| "Unknown".to_string());

        let model_name = cpuid
            .get_processor_brand_string()
            .map(|b| b.as_str().to_string())
            .unwrap_or_else(|| "Unknown CPU".to_string());

        let mut sys = System::new();
        sys.refresh_cpu_all();

        let logical_cores = sys.cpus().len();
        let fallback_physical = sys.physical_core_count().unwrap_or(logical_cores);

        let (physical_cores, has_hybrid, p_cores, e_cores) =
            if let Some(topo) = query_win32_core_topology(logical_cores) {
                (
                    topo.physical_cores.max(1),
                    topo.has_hybrid,
                    topo.p_core_count,
                    topo.e_core_count,
                )
            } else {
                // Safe fallback only when logical > physical and asymmetric HT reveals P vs E
                // (never compute p_cores = 0 when logical == physical on non-HT hybrid CPUs).
                let can_infer_ht_split = vendor == "GenuineIntel"
                    && fallback_physical > 0
                    && logical_cores > fallback_physical
                    && logical_cores != fallback_physical * 2;
                if can_infer_ht_split {
                    let p = logical_cores.saturating_sub(fallback_physical);
                    let e = (2 * fallback_physical).saturating_sub(logical_cores);
                    (fallback_physical, p > 0 && e > 0, p, e)
                } else {
                    (fallback_physical, false, 0, 0)
                }
            };

        Self {
            vendor,
            model_name,
            physical_cores,
            logical_cores,
            has_hybrid_topology: has_hybrid,
            p_core_count: p_cores,
            e_core_count: e_cores,
        }
    }
}

/// Base (nominal) clock of the processor in MHz (boost is above it). Cached; `None` when no
/// source reports it. Sources in order:
/// 1. the kernel's processor power information (`MaxMhz`),
/// 2. the clock Windows measured at boot (`CentralProcessor\0\~MHz`),
/// 3. the processor's own nominal ratio through PawnIO (Intel `MSR_PLATFORM_INFO`, AMD P0),
/// 4. WMI `Win32_Processor.MaxClockSpeed`.
///
/// Older PCs and some Windows 10 builds leave the first one empty, which hid every clock-based
/// cooling lever ("base clock unknown").
pub fn base_mhz() -> Option<u32> {
    static BASE: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *BASE.get_or_init(|| {
        let sources: [(&str, ClockSource); 4] = [
            ("power information", power_info_mhz),
            ("boot measurement", registry_mhz),
            ("processor ratio", super::cpu_temp::msr_nominal_mhz),
            ("WMI", wmi_max_clock_mhz),
        ];
        let found = sources.iter().find_map(|(name, read)| read().filter(|m| plausible_mhz(*m)).map(|m| (*name, m)));
        match found {
            Some((name, mhz)) => {
                tracing::info!("CPU base clock {mhz} MHz ({name})");
                Some(mhz)
            }
            None => {
                tracing::warn!("CPU base clock: no source reports it");
                None
            }
        }
    })
}

/// One way of finding the base clock.
type ClockSource = fn() -> Option<u32>;

/// A clock a real x86 processor can have (rejects 0 and garbage).
fn plausible_mhz(mhz: u32) -> bool {
    (400..=10_000).contains(&mhz)
}

/// `~MHz` of the first processor, measured by Windows at boot.
fn registry_mhz() -> Option<u32> {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD};
    let mut v = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: the output is one DWORD of `size` bytes.
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"),
            w!("~MHz"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut v).cast()),
            Some(&mut size),
        )
    };
    rc.is_ok().then_some(v)
}

/// `Win32_Processor.MaxClockSpeed` (highest of all sockets).
fn wmi_max_clock_mhz() -> Option<u32> {
    let wmi = super::wmi_lite::Wmi::connect("root\\cimv2")?;
    wmi.query("SELECT MaxClockSpeed FROM Win32_Processor", &["MaxClockSpeed"])?
        .into_iter()
        .filter_map(|row| row.into_iter().next().flatten()?.trim().parse::<u32>().ok())
        .max()
}

/// `MaxMhz` from the kernel's processor power information.
fn power_info_mhz() -> Option<u32> {
    {
        use windows::Win32::System::Power::{CallNtPowerInformation, ProcessorInformation};
        /// PROCESSOR_POWER_INFORMATION (one per logical processor).
        #[repr(C)]
        #[derive(Clone, Copy, Default)]
        struct Ppi {
            number: u32,
            max_mhz: u32,
            current_mhz: u32,
            mhz_limit: u32,
            max_idle_state: u32,
            current_idle_state: u32,
        }
        // One entry per logical processor of every group (the process affinity does not count).
        // SAFETY: plain query; 0xFFFF = ALL_PROCESSOR_GROUPS.
        let all = unsafe { windows::Win32::System::Threading::GetActiveProcessorCount(0xFFFF) } as usize;
        let n = all.max(std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)).clamp(1, 4096);
        let mut buf = vec![Ppi::default(); n];
        let bytes = (buf.len() * std::mem::size_of::<Ppi>()) as u32;
        // SAFETY: the output buffer is `bytes` long and holds plain integers.
        let status = unsafe { CallNtPowerInformation(ProcessorInformation, None, 0, Some(buf.as_mut_ptr().cast()), bytes) };
        if status.0 != 0 {
            return None;
        }
        buf.iter().map(|p| p.max_mhz).filter(|m| *m > 0).max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn implausible_clocks_are_not_taken() {
        assert!(!plausible_mhz(0));
        assert!(!plausible_mhz(1));
        assert!(!plausible_mhz(u32::MAX));
        assert!(plausible_mhz(1600));
        assert!(plausible_mhz(5800));
    }

    /// Read-only: every Windows PC reports its clock through at least one source.
    #[test]
    fn base_clock_is_found_on_this_pc() {
        if cfg!(target_arch = "x86_64") {
            assert!(base_mhz().is_some_and(plausible_mhz));
        }
    }

    #[test]
    fn test_classify_efficiency_records_hybrid_and_non_ht_and_uniform() {
        // Intel Core Ultra Series 2 (e.g. 8 P-cores without HT + 16 E-cores = 24 logical == 24 physical)
        let mut records = Vec::new();
        for i in 0..8 {
            records.push((1u8, vec![i]));
        }
        for i in 8..24 {
            records.push((0u8, vec![i]));
        }
        let ultra = classify_efficiency_records(&records, 24).unwrap();
        assert!(ultra.has_hybrid);
        assert_eq!(ultra.physical_cores, 24);
        assert_eq!(ultra.p_core_count, 8);
        assert_eq!(ultra.e_core_count, 16);
        assert_eq!(ultra.logical_core_types[0], "P-Core");
        assert_eq!(ultra.logical_core_types[8], "E-Core");

        // Uniform non-hybrid CPU (single EfficiencyClass = 0)
        let uniform_recs: Vec<(u8, Vec<usize>)> =
            (0..8).map(|i| (0u8, vec![i * 2, i * 2 + 1])).collect();
        let ryzen = classify_efficiency_records(&uniform_recs, 16).unwrap();
        assert!(!ryzen.has_hybrid);
        assert_eq!(ryzen.physical_cores, 8);
        assert_eq!(ryzen.p_core_count, 0);
        assert_eq!(ryzen.e_core_count, 0);
        assert!(ryzen.logical_core_types.iter().all(|&l| l == "Core"));
    }

    #[test]
    fn test_cpu_detect_host_safe() {
        let info = CpuInfo::detect();
        assert!(info.logical_cores >= 1);
        assert!(info.physical_cores >= 1);
        if info.has_hybrid_topology {
            assert!(info.p_core_count > 0);
        }
    }
}
