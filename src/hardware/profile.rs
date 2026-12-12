//! What this PC is: processor maker and generation, desktop or laptop, power source, virtual
//! machine, graphics cards. Detected once at start-up (cheap calls only) so the modes and the
//! sensor engine adapt to the hardware instead of to one test machine.

use serde::Serialize;

/// Processor maker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CpuMaker {
    Amd,
    Intel,
    Other,
}

/// Desktop, laptop (has a battery), or virtual machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum FormFactor {
    Desktop,
    Laptop,
    VirtualMachine,
}

/// The facts the modes and sensors decide on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HwProfile {
    pub maker: CpuMaker,
    /// CPUID family and model (AMD 0x19 = Zen 3/4, 0x1A = Zen 5; Intel 6 + model).
    pub family: u32,
    pub model: u32,
    pub brand: String,
    /// Nominal clock in MHz (boost is above it), when Windows reports it.
    pub base_mhz: Option<u32>,
    pub logical_cores: usize,
    /// Intel P-cores + E-cores.
    pub hybrid: bool,
    pub form: FormFactor,
    /// x86-64 (false on ARM: no CPU sensor route, most power controls do nothing).
    pub x86: bool,
}

impl HwProfile {
    /// The profile of this PC (detected once).
    pub fn get() -> &'static HwProfile {
        static P: std::sync::OnceLock<HwProfile> = std::sync::OnceLock::new();
        P.get_or_init(detect)
    }

    /// Mobile part: low nominal clock or a battery. Mobile chips boost far above base, so the
    /// mode caps are set as a share of that headroom instead of a small step above base.
    pub fn mobile(&self) -> bool {
        self.form == FormFactor::Laptop || self.base_mhz.is_some_and(|b| b < 2800)
    }

    /// Short text for the hardware card and logs ("AMD Zen 4 · desktop · 12 threads").
    pub fn summary(&self) -> String {
        let form = match self.form {
            FormFactor::Desktop => "desktop",
            FormFactor::Laptop => "laptop",
            FormFactor::VirtualMachine => "virtual machine",
        };
        let gen = generation(self.maker, self.family, self.model);
        let mut s = match gen {
            Some(g) => g.to_string(),
            None => self.brand.clone(),
        };
        s.push_str(&format!(" · {form} · {} threads", self.logical_cores));
        if self.hybrid {
            s.push_str(" · P+E cores");
        }
        s
    }
}

/// Maker from the CPUID vendor string.
pub fn maker_of(vendor: &str) -> CpuMaker {
    match vendor.trim() {
        "AuthenticAMD" | "HygonGenuine" => CpuMaker::Amd,
        "GenuineIntel" => CpuMaker::Intel,
        _ => CpuMaker::Other,
    }
}

/// Family name of common processors, from CPUID (None = not in the table; the brand is shown).
pub fn generation(maker: CpuMaker, family: u32, model: u32) -> Option<&'static str> {
    Some(match (maker, family) {
        (CpuMaker::Amd, 0x17) if model >= 0x30 => "AMD Zen 2",
        (CpuMaker::Amd, 0x17) => "AMD Zen / Zen+",
        (CpuMaker::Amd, 0x19) if (0x10..=0x1F).contains(&model) || (0x60..=0x7F).contains(&model) || (0xA0..=0xAF).contains(&model) => "AMD Zen 4",
        (CpuMaker::Amd, 0x19) => "AMD Zen 3",
        (CpuMaker::Amd, 0x1A) => "AMD Zen 5",
        (CpuMaker::Amd, 0x10..=0x16) => "AMD K10 / Bulldozer",
        (CpuMaker::Intel, 6) => match model {
            0x8E | 0x9E => "Intel 7th-9th gen",
            0xA5 | 0xA6 => "Intel 10th gen",
            0xA7 | 0x8C | 0x8D => "Intel 11th gen",
            0x97 | 0x9A => "Intel 12th gen",
            0xB7 | 0xBA => "Intel 13th gen",
            0xBF => "Intel 12th-14th gen",
            0xAA | 0xAC => "Intel Core Ultra 1",
            0xC5 | 0xC6 | 0xBD => "Intel Core Ultra 2",
            _ => return None,
        },
        _ => return None,
    })
}

/// True when CPUID says a hypervisor runs this OS (leaf 1, ECX bit 31).
fn in_virtual_machine() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: CPUID leaf 1 exists on every x86-64 processor.
        let l1 = std::arch::x86_64::__cpuid(1);
        // Windows with Hyper-V/VBS enabled also sets the bit on real hardware; the root
        // partition still sees a battery and real sensors, so a VM is only assumed when the
        // hypervisor vendor is not Microsoft's root or the system model says so.
        if l1.ecx & (1 << 31) == 0 {
            return false;
        }
        system_model_is_virtual()
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

/// Firmware system manufacturer/model of a virtual machine (Hyper-V, VMware, VirtualBox, QEMU).
fn system_model_is_virtual() -> bool {
    let read = |name: &str| -> Option<String> {
        let key = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
            .open_subkey("HARDWARE\\DESCRIPTION\\System\\BIOS")
            .ok()?;
        key.get_value::<String, _>(name).ok()
    };
    let text = format!(
        "{} {}",
        read("SystemManufacturer").unwrap_or_default(),
        read("SystemProductName").unwrap_or_default()
    );
    is_virtual_model(&text)
}

/// Whether firmware text names a virtual machine.
pub fn is_virtual_model(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    ["virtual machine", "vmware", "virtualbox", "qemu", "kvm", "xen", "parallels", "bochs"]
        .iter()
        .any(|k| t.contains(k))
}

/// A battery is present (laptop, tablet, UPS-less desktops report "no system battery").
fn has_battery() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut st = SYSTEM_POWER_STATUS::default();
    // SAFETY: plain out-parameter.
    if unsafe { GetSystemPowerStatus(&mut st) }.is_err() {
        return false;
    }
    battery_present(st.BatteryFlag, st.BatteryLifePercent)
}

/// `BatteryFlag` 128 = no system battery, 255 = unknown.
pub fn battery_present(flag: u8, percent: u8) -> bool {
    flag & 128 == 0 && !(flag == 255 && percent == 255)
}

fn detect() -> HwProfile {
    let id = super::cpu_temp::cpuid();
    let maker = maker_of(&id.vendor);
    let info = super::cpu::CpuInfo::detect();
    let form = if in_virtual_machine() {
        FormFactor::VirtualMachine
    } else if has_battery() {
        FormFactor::Laptop
    } else {
        FormFactor::Desktop
    };
    HwProfile {
        maker,
        family: id.family,
        model: id.model,
        brand: if id.brand.trim().is_empty() { info.model_name.trim().to_string() } else { id.brand.trim().to_string() },
        base_mhz: super::cpu::base_mhz(),
        logical_cores: info.logical_cores,
        hybrid: info.has_hybrid_topology,
        form,
        x86: cfg!(target_arch = "x86_64"),
    }
}

/// Built-in profiles of common machines, for tests of every path without that hardware.
#[doc(hidden)]
pub mod fixtures {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    fn p(maker: CpuMaker, family: u32, model: u32, brand: &str, base: Option<u32>, threads: usize, hybrid: bool, form: FormFactor) -> HwProfile {
        HwProfile { maker, family, model, brand: brand.into(), base_mhz: base, logical_cores: threads, hybrid, form, x86: true }
    }

    /// (label, profile) for every family the modes and sensors must handle.
    pub fn all() -> Vec<(&'static str, HwProfile)> {
        use CpuMaker::*;
        use FormFactor::*;
        vec![
            ("Ryzen 7 2700X", p(Amd, 0x17, 0x08, "AMD Ryzen 7 2700X", Some(3700), 16, false, Desktop)),
            ("Ryzen 5 3600", p(Amd, 0x17, 0x71, "AMD Ryzen 5 3600", Some(3600), 12, false, Desktop)),
            ("Ryzen 7 5800X", p(Amd, 0x19, 0x21, "AMD Ryzen 7 5800X", Some(3800), 16, false, Desktop)),
            ("Ryzen 5 7600", p(Amd, 0x19, 0x61, "AMD Ryzen 5 7600 6-Core Processor", Some(3800), 12, false, Desktop)),
            ("Ryzen 9 9950X", p(Amd, 0x1A, 0x44, "AMD Ryzen 9 9950X", Some(4300), 32, false, Desktop)),
            ("Ryzen 7 7840U", p(Amd, 0x19, 0x74, "AMD Ryzen 7 7840U", Some(3300), 16, false, Laptop)),
            ("Ryzen 5 5500U", p(Amd, 0x17, 0x68, "AMD Ryzen 5 5500U", Some(2100), 12, false, Laptop)),
            ("Core i7-8700K", p(Intel, 6, 0x9E, "Intel Core i7-8700K", Some(3700), 12, false, Desktop)),
            ("Core i5-10400", p(Intel, 6, 0xA5, "Intel Core i5-10400", Some(2900), 12, false, Desktop)),
            ("Core i9-12900K", p(Intel, 6, 0x97, "12th Gen Intel Core i9-12900K", Some(3200), 24, true, Desktop)),
            ("Core i7-13700H", p(Intel, 6, 0xBA, "13th Gen Intel Core i7-13700H", Some(2400), 20, true, Laptop)),
            ("Core i9-14900K", p(Intel, 6, 0xB7, "Intel Core i9-14900K", Some(3200), 32, true, Desktop)),
            ("Core Ultra 7 155H", p(Intel, 6, 0xAA, "Intel Core Ultra 7 155H", Some(1400), 22, true, Laptop)),
            ("Core Ultra 9 285K", p(Intel, 6, 0xC6, "Intel Core Ultra 9 285K", Some(3700), 24, true, Desktop)),
            ("Hyper-V guest", p(Amd, 0x19, 0x61, "AMD Ryzen 5 7600", Some(3800), 4, false, VirtualMachine)),
            ("No base clock", p(Intel, 6, 0x9E, "Intel CPU", None, 8, false, Desktop)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makers_and_generations() {
        assert_eq!(maker_of("AuthenticAMD"), CpuMaker::Amd);
        assert_eq!(maker_of("GenuineIntel"), CpuMaker::Intel);
        assert_eq!(maker_of("CentaurHauls"), CpuMaker::Other);
        assert_eq!(generation(CpuMaker::Amd, 0x19, 0x61), Some("AMD Zen 4"));
        assert_eq!(generation(CpuMaker::Amd, 0x19, 0x21), Some("AMD Zen 3"));
        assert_eq!(generation(CpuMaker::Amd, 0x1A, 0x44), Some("AMD Zen 5"));
        assert_eq!(generation(CpuMaker::Amd, 0x17, 0x71), Some("AMD Zen 2"));
        assert_eq!(generation(CpuMaker::Intel, 6, 0x97), Some("Intel 12th gen"));
        assert_eq!(generation(CpuMaker::Intel, 6, 0x01), None);
    }

    #[test]
    fn battery_and_vm_text() {
        assert!(!battery_present(128, 255));
        assert!(!battery_present(255, 255));
        assert!(battery_present(8, 80));
        assert!(battery_present(1, 100));
        assert!(is_virtual_model("Microsoft Corporation Virtual Machine"));
        assert!(is_virtual_model("QEMU Standard PC"));
        assert!(!is_virtual_model("Gigabyte Technology Co., Ltd. A620M H"));
    }

    #[test]
    fn every_fixture_gets_a_summary_and_mobile_flag() {
        for (label, p) in fixtures::all() {
            let s = p.summary();
            assert!(!s.is_empty(), "{label}");
            if p.form == FormFactor::Laptop {
                assert!(p.mobile(), "{label}");
            }
        }
        let r7600 = &fixtures::all()[3].1;
        assert!(!r7600.mobile());
        assert_eq!(r7600.summary(), "AMD Zen 4 · desktop · 12 threads");
    }

    #[test]
    fn this_pc_profile_is_sane() {
        let p = HwProfile::get();
        assert!(p.logical_cores >= 1);
        assert!(p.base_mhz.is_none_or(|b| b > 0));
    }
}
