//! The temperature engine: one plan per PC that says, device by device, which sources to try
//! and in what order. Step 1 of every reading is this plan, built from the hardware profile, so
//! a virtual machine never opens a kernel driver, an ARM PC never loads x86 modules, and each
//! graphics card is asked through its own vendor's library first.

use super::cpu_temp::CpuTempSource;
use super::gpu::GpuVendor;
use super::profile::{CpuMaker, FormFactor, HwProfile};

/// Graphics card sources, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuSource {
    /// NVIDIA driver library (nvml.dll).
    Nvml,
    /// AMD driver library (atiadlxx.dll).
    Adl,
    /// Intel Graphics Control Library (ControlLib.dll).
    Igcl,
    /// Windows graphics kernel, every vendor (temperature only).
    Kernel,
}

/// Which sources to try, in order, for each device of this PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePlan {
    pub cpu: Vec<CpuTempSource>,
    pub gpu: Vec<GpuSource>,
    /// Motherboard Super I/O chip through PawnIO.
    pub board: bool,
    /// Drive temperatures (SMART / NVMe).
    pub drives: bool,
    /// Laptop embedded controller through PawnIO (fan speed, read-only).
    pub laptop_ec: bool,
}

/// The plan for a profile and the graphics vendors present (pure, for tests).
pub fn plan_for(p: &HwProfile, gpus: &[GpuVendor]) -> SourcePlan {
    let vm = p.form == FormFactor::VirtualMachine;
    // PawnIO only where it can work: real x86 hardware with a module for this processor.
    let pawn = !vm && p.x86 && matches!(p.maker, CpuMaker::Amd | CpuMaker::Intel);
    let mut cpu = Vec::new();
    if pawn {
        cpu.push(CpuTempSource::PawnIo);
    }
    // Sensor tools the user already runs: they read the same sensor through their own driver.
    cpu.extend([CpuTempSource::HwInfo, CpuTempSource::CoreTemp, CpuTempSource::Aida64, CpuTempSource::LibreHardwareMonitor]);
    // Last: the ACPI zone (often a board sensor; trusted only when the value can be the CPU's).
    if !vm {
        cpu.push(CpuTempSource::AcpiZone);
    }

    let mut gpu = Vec::new();
    for v in gpus {
        let s = match v {
            GpuVendor::Nvidia => GpuSource::Nvml,
            GpuVendor::Amd => GpuSource::Adl,
            GpuVendor::Intel => GpuSource::Igcl,
            _ => continue,
        };
        if !gpu.contains(&s) {
            gpu.push(s);
        }
    }
    // The graphics kernel fills in any card its vendor library did not answer for.
    gpu.push(GpuSource::Kernel);

    SourcePlan {
        cpu,
        gpu,
        board: pawn && p.form != FormFactor::Laptop,
        drives: !vm,
        laptop_ec: pawn && p.form == FormFactor::Laptop,
    }
}

/// Graphics vendors present on this PC (from the display adapters in the registry; cached).
pub fn gpu_vendors() -> &'static [GpuVendor] {
    static V: std::sync::OnceLock<Vec<GpuVendor>> = std::sync::OnceLock::new();
    V.get_or_init(|| {
        let mut v: Vec<GpuVendor> = super::gpu::detect_gpus().into_iter().map(|g| g.vendor).collect();
        v.dedup();
        v
    })
}

/// The plan for this PC (built once).
pub fn plan() -> &'static SourcePlan {
    static P: std::sync::OnceLock<SourcePlan> = std::sync::OnceLock::new();
    P.get_or_init(|| plan_for(HwProfile::get(), gpu_vendors()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::profile::fixtures;

    fn profile(label: &str) -> HwProfile {
        fixtures::all().into_iter().find(|f| f.0 == label).unwrap().1
    }

    #[test]
    fn real_hardware_starts_with_the_cpu_sensor_and_ends_with_acpi() {
        for (label, p) in fixtures::all() {
            let plan = plan_for(&p, &[GpuVendor::Nvidia]);
            if p.form == FormFactor::VirtualMachine {
                assert!(!plan.cpu.contains(&CpuTempSource::PawnIo), "{label}");
                assert!(!plan.cpu.contains(&CpuTempSource::AcpiZone), "{label}");
                assert!(!plan.board && !plan.drives && !plan.laptop_ec, "{label}");
            } else {
                assert_eq!(plan.cpu.first(), Some(&CpuTempSource::PawnIo), "{label}");
                assert_eq!(plan.cpu.last(), Some(&CpuTempSource::AcpiZone), "{label}");
            }
            assert_eq!(plan.gpu.last(), Some(&GpuSource::Kernel), "{label}");
        }
    }

    #[test]
    fn each_gpu_vendor_gets_its_own_library_first() {
        let p = profile("Core i7-13700H");
        let plan = plan_for(&p, &[GpuVendor::Intel, GpuVendor::Nvidia, GpuVendor::Intel]);
        assert_eq!(plan.gpu, vec![GpuSource::Igcl, GpuSource::Nvml, GpuSource::Kernel]);
        let plan = plan_for(&profile("Ryzen 7 7840U"), &[GpuVendor::Amd]);
        assert_eq!(plan.gpu, vec![GpuSource::Adl, GpuSource::Kernel]);
        // Laptops: no Super I/O probing (embedded controllers, not desktop chips).
        assert!(!plan.board);
        assert!(plan.laptop_ec, "laptops read fans from the embedded controller");
        let desktop = plan_for(&profile("Ryzen 5 7600"), &[]);
        assert!(desktop.board && !desktop.laptop_ec);
    }

    #[test]
    fn arm_and_unknown_makers_skip_pawnio() {
        let arm = HwProfile { x86: false, ..profile("Ryzen 5 7600") };
        assert!(!plan_for(&arm, &[]).cpu.contains(&CpuTempSource::PawnIo));
        let other = HwProfile { maker: CpuMaker::Other, ..profile("Ryzen 5 7600") };
        assert!(!plan_for(&other, &[]).cpu.contains(&CpuTempSource::PawnIo));
    }
}
