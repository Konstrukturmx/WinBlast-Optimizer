//! Laptop fan speeds from the firmware (1.9.1), read-only.
//!
//! Laptop fans hang on the embedded controller (EC), not on a Super I/O chip. The readers below
//! are tried in order after the sensor tools, each only on the maker's own laptops:
//!
//! 1. Vendor WMI (no driver): Lenovo "Other Mode" capability IDs, the older Lenovo fan method,
//!    MSI `Get_Fan` and Acer `GetGamingSysInfo`. ASUS, HP and Dell live in `fans.rs`.
//! 2. The EC itself through PawnIO's signed `LpcACPIEC` module, with the standard ACPI EC read
//!    command, only where the fan registers are a documented standard (ThinkPad 0x84/0x85).
//!
//! Each method's documentation is the Linux kernel's `lenovo-wmi-other`, `msi-wmi-platform` and
//! `acer-wmi` drivers and `thinkpad-acpi`. No value is ever estimated: a source that does not
//! answer gives no rows, and the fan stays "—". The ACPI fan device (`_FST`) has no user-mode
//! path on Windows, so it is not used.

use super::wmi_lite::{Arg, Wmi};

/// Firmware identity from the SMBIOS strings Windows copies into the registry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Firmware {
    /// Lower case, e.g. "lenovo", "micro-star international co., ltd.".
    pub maker: String,
    /// Lower case `SystemFamily` and `SystemVersion` (ThinkPads name themselves there).
    pub family: String,
    pub version: String,
}

impl Firmware {
    pub fn get() -> &'static Firmware {
        static F: std::sync::OnceLock<Firmware> = std::sync::OnceLock::new();
        F.get_or_init(|| {
            let key = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
                .open_subkey("HARDWARE\\DESCRIPTION\\System\\BIOS")
                .ok();
            let read = |name: &str| -> String {
                key.as_ref()
                    .and_then(|k| k.get_value::<String, _>(name).ok())
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase()
            };
            Firmware { maker: read("SystemManufacturer"), family: read("SystemFamily"), version: read("SystemVersion") }
        })
    }

    pub fn lenovo(&self) -> bool {
        self.maker.starts_with("lenovo")
    }

    pub fn thinkpad(&self) -> bool {
        self.lenovo() && (self.family.starts_with("thinkpad") || self.version.starts_with("thinkpad"))
    }

    pub fn msi(&self) -> bool {
        self.maker.starts_with("micro-star") || self.maker == "msi"
    }

    pub fn acer(&self) -> bool {
        self.maker.starts_with("acer")
    }
}

/// A fan speed from a laptop source: (name, RPM).
pub type Fan = (String, u32);

/// Plausible fan speed: below 20 000 RPM. A stopped fan (0) is a real reading.
fn plausible(rpm: u64) -> Option<u32> {
    (rpm < 20_000).then_some(rpm as u32)
}

// ── Lenovo ───────────────────────────────────────────────────────────────────

/// Capability ID of a fan's current RPM: device 0x04 (fan), feature 0x03 (RPM), mode 0, type =
/// fan number from 1.
pub fn lenovo_fan_id(fan: u32) -> u32 {
    0x0403_0000 | fan
}

/// Fan numbers whose RPM can be read: their capability row has the VALID and GET bits.
pub fn lenovo_readable_fans(rows: &[(u32, u32)]) -> Vec<u32> {
    let mut fans: Vec<u32> = rows
        .iter()
        .filter(|(id, cap)| id & 0xFFFF_FF00 == 0x0403_0000 && cap & 0b11 == 0b11)
        .map(|(id, _)| id & 0xFF)
        .filter(|n| (1..=4).contains(n))
        .collect();
    fans.sort_unstable();
    fans.dedup();
    fans
}

/// Name of Lenovo fan `n` (1 = CPU, 2 = GPU on Legion and LOQ).
fn lenovo_fan_name(n: u32) -> String {
    match n {
        1 => "CPU fan".into(),
        2 => "GPU fan".into(),
        n => format!("Fan {n}"),
    }
}

fn number(s: &str) -> Option<u64> {
    s.trim().parse().ok()
}

pub fn lenovo() -> Vec<Fan> {
    if !Firmware::get().lenovo() {
        return Vec::new();
    }
    let Some(w) = Wmi::connect(r"root\wmi") else { return Vec::new() };
    // Newer models: the "Other Mode" method, gated by the capability table.
    let rows: Vec<(u32, u32)> = w
        .query("SELECT IDs, Capability FROM LENOVO_CAPABILITY_DATA_00", &["IDs", "Capability"])
        .unwrap_or_default()
        .into_iter()
        .filter_map(|r| Some((number(r.first()?.as_deref()?)? as u32, number(r.get(1)?.as_deref()?)? as u32)))
        .collect();
    let mut out: Vec<Fan> = lenovo_readable_fans(&rows)
        .into_iter()
        .filter_map(|n| {
            let id = lenovo_fan_id(n) as i32;
            let v = w.invoke("LENOVO_OTHER_METHOD", "GetFeatureValue", &[("IDs", Arg::I32(id))])?.text("Value")?;
            Some((lenovo_fan_name(n), plausible(number(&v)?)?))
        })
        .collect();
    if !out.is_empty() {
        return out;
    }
    // Older Legion models: the fan method, only for fans listed in the fan table (on some
    // ThinkBooks the method exists but is an empty stub).
    let listed: Vec<u32> = w
        .query("SELECT Fan_Id FROM LENOVO_FAN_TABLE_DATA", &["Fan_Id"])
        .unwrap_or_default()
        .into_iter()
        .filter_map(|r| number(r.first()?.as_deref()?).map(|v| v as u32))
        .collect();
    for (id, name) in [(0u32, "CPU fan"), (1, "GPU fan")] {
        if !listed.contains(&id) {
            continue;
        }
        if let Some(rpm) = w
            .call("LENOVO_FAN_METHOD", "Fan_GetCurrentFanSpeed", &[("FanID", id as i32)], "CurrentFanSpeed")
            .and_then(|v| number(&v))
            .and_then(plausible)
        {
            out.push((name.into(), rpm));
        }
    }
    out
}

// ── MSI ──────────────────────────────────────────────────────────────────────

/// `Get_Fan` answer: byte 0 = status (0 = failed), then four big-endian 16-bit readings;
/// RPM = 480 000 / reading. Fan 1 is always listed when the call worked (it may stand still);
/// the others only when they report a reading.
pub fn parse_msi(out: &[u8]) -> Vec<Fan> {
    if out.first().copied().unwrap_or(0) == 0 {
        return Vec::new();
    }
    (0..4)
        .filter_map(|i| {
            let raw = u16::from_be_bytes([*out.get(1 + 2 * i)?, *out.get(2 + 2 * i)?]);
            let rpm = if raw == 0 { 0 } else { 480_000 / u64::from(raw) };
            (raw != 0 || i == 0).then_some((format!("Fan {}", i + 1), plausible(rpm)?))
        })
        .collect()
}

pub fn msi() -> Vec<Fan> {
    if !Firmware::get().msi() {
        return Vec::new();
    }
    let Some(w) = Wmi::connect(r"root\wmi") else { return Vec::new() };
    // Subfeature 0 = fan speed sensors; the firmware always takes 32 bytes.
    let input = [0u8; 32];
    w.invoke("MSI_ACPI", "Get_Fan", &[("Data", Arg::Package("Package_32", &input))])
        .and_then(|o| o.package("Data"))
        .map(|b| parse_msi(&b))
        .unwrap_or_default()
}

// ── Acer ─────────────────────────────────────────────────────────────────────

/// Sensor IDs of `GetGamingSysInfo`: CPU fan 0x02, GPU fan 0x06.
const ACER_FANS: [(u64, &str); 2] = [(0x02, "CPU fan"), (0x06, "GPU fan")];

/// Supported sensors (command 0): sensor `id` is supported when bit `id - 1` of bits 24..39 is set.
pub fn acer_supported(answer: u64, id: u64) -> bool {
    answer & 0xFF == 0 && (answer >> 24) & 0xFFFF & (1 << (id - 1)) != 0
}

/// Sensor reading (command 1): bits 0..7 = status (0 = OK), bits 8..23 = RPM.
pub fn acer_rpm(answer: u64) -> Option<u32> {
    if answer & 0xFF != 0 {
        return None;
    }
    plausible((answer >> 8) & 0xFFFF)
}

pub fn acer() -> Vec<Fan> {
    if !Firmware::get().acer() {
        return Vec::new();
    }
    let Some(w) = Wmi::connect(r"root\wmi") else { return Vec::new() };
    // The parameter names differ between models: the first input and the first output are used.
    let ask = |input: u64| -> Option<u64> {
        let o = w.invoke("AcerGamingFunction", "GetGamingSysInfo", &[("", Arg::U64(input))])?;
        let name = o.names().into_iter().next()?;
        number(&o.text(&name)?)
    };
    let Some(supported) = ask(0) else { return Vec::new() };
    ACER_FANS
        .iter()
        .filter(|(id, _)| acer_supported(supported, *id))
        .filter_map(|(id, name)| Some(((*name).to_string(), acer_rpm(ask((id << 8) | 0x01)?)?)))
        .collect()
}

// ── Embedded controller (PawnIO LpcACPIEC) ───────────────────────────────────

const MOD_EC: &[u8] = include_bytes!("../../assets/pawnio/LpcACPIEC.bin");

/// ACPI EC ports and status bits.
const EC_DATA: u64 = 0x62;
const EC_CMD: u64 = 0x66;
const EC_OBF: u64 = 0x01;
const EC_IBF: u64 = 0x02;
/// ACPI "read EC" command.
const EC_READ: u64 = 0x80;

/// The EC module and the standard ACPI EC read transaction. The module only allows ports
/// 0x62/0x66; every access holds the shared `Global\Access_EC` lock and every wait is bounded.
struct Ec(super::pawnio::Module);

impl Ec {
    fn open() -> Option<Self> {
        super::pawnio::Module::open(MOD_EC).ok().map(Ec)
    }

    fn inb(&self, port: u64) -> Option<u64> {
        self.0.one("ioctl_pio_read", &[port]).map(|v| v & 0xFF)
    }

    fn outb(&self, port: u64, value: u64) -> Option<()> {
        self.0.exec("ioctl_pio_write", &[port, value], 0).map(|_| ())
    }

    /// Wait until `(status & mask) == want`, at most 10 ms.
    fn wait(&self, mask: u64, want: u64) -> Option<()> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(10);
        loop {
            let s = self.inb(EC_CMD)?;
            if s == 0xFF {
                return None; // no EC answers at these ports
            }
            if s & mask == want {
                return Some(());
            }
            if std::time::Instant::now() > deadline {
                return None;
            }
            std::hint::spin_loop();
        }
    }

    /// One byte of EC space. The caller holds the EC lock.
    fn read(&self, addr: u8) -> Option<u8> {
        self.wait(EC_IBF, 0)?;
        self.outb(EC_CMD, EC_READ)?;
        self.wait(EC_IBF, 0)?;
        self.outb(EC_DATA, u64::from(addr))?;
        self.wait(EC_OBF, EC_OBF)?;
        self.inb(EC_DATA).map(|v| v as u8)
    }
}

/// ThinkPad fan tachometer: EC 0x84 (low byte) then 0x85 (high byte), RPM.
pub fn thinkpad_rpm(lo: u8, hi: u8) -> Option<u32> {
    let raw = u16::from_le_bytes([lo, hi]);
    // 0xFFFF = no tachometer behind these registers (non-standard EC).
    (raw != 0xFFFF).then_some(raw).and_then(|r| plausible(u64::from(r)))
}

/// ThinkPad fan 1 from the EC. Only fan 1: fan 2 would need a write to a select register.
pub fn thinkpad_ec() -> Vec<Fan> {
    let fw = Firmware::get();
    if !fw.thinkpad() || !super::pawnio::pawnio_installed() {
        return Vec::new();
    }
    static EC: std::sync::Mutex<Option<Ec>> = std::sync::Mutex::new(None);
    let mut guard = EC.lock().unwrap_or_else(|p| p.into_inner());
    if guard.is_none() {
        *guard = Ec::open();
    }
    let Some(ec) = guard.as_ref() else { return Vec::new() };
    let Some(_lock) = super::pawnio::EcLock::take() else { return Vec::new() };
    // Two reads must agree within 15 %: a register that is not a tachometer rarely does.
    let sample = || -> Option<u32> { thinkpad_rpm(ec.read(0x84)?, ec.read(0x85)?) };
    match (sample(), sample()) {
        (Some(a), Some(b)) if a.abs_diff(b) <= a.max(b) * 15 / 100 + 50 => vec![("Fan".into(), b)],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firmware_names() {
        let f = |maker: &str, family: &str, version: &str| Firmware {
            maker: maker.into(),
            family: family.into(),
            version: version.into(),
        };
        assert!(f("lenovo", "thinkpad t14 gen 3", "").thinkpad());
        assert!(f("lenovo", "", "thinkpad x1 carbon").thinkpad());
        assert!(!f("lenovo", "legion 5 15arh7", "").thinkpad());
        assert!(f("lenovo", "legion 5 15arh7", "").lenovo());
        assert!(!f("ibm", "thinkpad", "").thinkpad());
        assert!(f("micro-star international co., ltd.", "", "").msi());
        assert!(f("acer", "predator", "").acer());
        assert!(!f("asustek computer inc.", "", "").acer());
    }

    #[test]
    fn lenovo_ids_and_capabilities() {
        assert_eq!(lenovo_fan_id(1), 0x0403_0001);
        assert_eq!(lenovo_fan_id(2), 0x0403_0002);
        let rows = [
            (0x0403_0002, 0b11), // GPU fan readable
            (0x0403_0001, 0b111), // CPU fan readable and settable
            (0x0403_0003, 0b01), // valid, but no GET
            (0x0402_0001, 0b11), // another feature
            (0x0403_0009, 0b11), // out of range
            (0x0403_0001, 0b11), // duplicate row
        ];
        assert_eq!(lenovo_readable_fans(&rows), vec![1, 2]);
        assert!(lenovo_readable_fans(&[]).is_empty());
        assert_eq!(lenovo_fan_name(1), "CPU fan");
        assert_eq!(lenovo_fan_name(3), "Fan 3");
    }

    #[test]
    fn msi_buffer() {
        let mut b = [0u8; 32];
        assert!(parse_msi(&b).is_empty(), "status 0 = failed");
        b[0] = 1;
        // Fan 1: 480 000 / 0x00A0 (160) = 3000 RPM; fan 2: 480 000 / 0x0190 (400) = 1200 RPM.
        b[1..5].copy_from_slice(&[0x00, 0xA0, 0x01, 0x90]);
        assert_eq!(parse_msi(&b), vec![("Fan 1".into(), 3000), ("Fan 2".into(), 1200)]);
        // Fan 1 standing still is still listed; empty channels 2..4 are not.
        b[1..5].copy_from_slice(&[0, 0, 0, 0]);
        assert_eq!(parse_msi(&b), vec![("Fan 1".into(), 0)]);
        // A reading of 1 would be 480 000 RPM: not a real fan.
        b[1..3].copy_from_slice(&[0, 1]);
        assert!(parse_msi(&b).is_empty());
        assert!(parse_msi(&[1, 0]).is_empty(), "short buffer");
    }

    #[test]
    fn acer_answers() {
        // Bits 24..39 = supported sensors: CPU fan (id 2 -> bit 1) and GPU fan (id 6 -> bit 5).
        let supported = ((1u64 << 1) | (1 << 5)) << 24;
        assert!(acer_supported(supported, 0x02));
        assert!(acer_supported(supported, 0x06));
        assert!(!acer_supported(supported, 0x01));
        assert!(!acer_supported(supported | 1, 0x02), "failed status");
        assert_eq!(acer_rpm(2450 << 8), Some(2450));
        assert_eq!(acer_rpm((2450 << 8) | 1), None);
        assert_eq!(acer_rpm(0), Some(0));
    }

    #[test]
    fn thinkpad_tachometer() {
        // 0x0F3C = 3900 RPM, low byte first.
        assert_eq!(thinkpad_rpm(0x3C, 0x0F), Some(3900));
        assert_eq!(thinkpad_rpm(0, 0), Some(0));
        assert_eq!(thinkpad_rpm(0xFF, 0xFF), None);
        assert_eq!(thinkpad_rpm(0x30, 0x75), None, "30 000 RPM is not a laptop fan");
    }

    #[test]
    fn readers_never_panic_and_stay_empty_off_their_maker() {
        // On a desktop or a VM every reader returns nothing; on a laptop only real readings.
        std::thread::spawn(|| {
            for fans in [lenovo(), msi(), acer(), thinkpad_ec()] {
                assert!(fans.iter().all(|(_, rpm)| *rpm < 20_000), "{fans:?}");
            }
        })
        .join()
        .unwrap();
    }
}
