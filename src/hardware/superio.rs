//! Motherboard Super I/O sensors through the PawnIO LpcIO module, read-only (1.9.1).
//!
//! The Super I/O chip on the board measures the board temperatures, the fan speeds and the
//! supply voltages. WinBlast0 reads it the way LibreHardwareMonitor and the Linux `it87`,
//! `nct6775`, `nct6683` and `f71882fg` drivers do, through PawnIO's signed `LpcIO` module
//! (shipped in `assets/pawnio`, LGPL-2.1):
//!
//! - `ioctl_select_slot [slot]`: slot 0 is ports 0x2E/0x2F, slot 1 is 0x4E/0x4F.
//! - `ioctl_superio_inb/inw [reg]`, `ioctl_superio_outb [reg, value]`: configuration registers.
//! - `ioctl_find_bars`: in configuration mode, lets the module use the chip's own I/O ranges.
//! - `ioctl_pio_inb [port]`, `ioctl_pio_outb [port, value]`: those ranges and the slot ports.
//!
//! Nothing here changes the chip. The only writes are the documented enter/exit keys of the
//! configuration mode, the logical device select, and the index (and bank) selects needed to read
//! a register. Fan, PWM and control registers are never written. Every access holds the
//! `Global\Access_ISABUS.HTP.Method` mutex that other sensor tools take; when it is busy the read
//! is skipped. Unknown chips give `None`, and readings that are not plausible are dropped.

use std::cell::Cell;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub use super::pawnio::DriverState;
use super::pawnio::Module;

const MOD_LPCIO: &[u8] = include_bytes!("../../assets/pawnio/LpcIO.bin");

/// Board sensors of the Super I/O chip(s).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BoardSensors {
    /// Chip name, e.g. "IT8689E" (two chips: "IT8689E + IT8792E").
    pub chip: String,
    pub temps: Vec<(String, f32)>,
    pub fans: Vec<(String, u32)>,
    pub volts: Vec<(String, f32)>,
}

// ── Chips (pure, unit-tested) ────────────────────────────────────────────────

/// How a chip family is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// ITE IT86xx/IT87xx environment controller.
    Ite,
    /// Nuvoton NCT677x/679x hardware monitor (banked registers).
    Nuvoton,
    /// Nuvoton NCT6683D/6686D/6687D (registers behind an EC page window).
    NuvotonEc,
    /// Winbond W836xx hardware monitor (banked registers).
    Winbond,
    /// Fintek F718xx hardware monitor.
    Fintek,
}

/// Supported Super I/O chips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    It8613E,
    It8620E,
    It8625E,
    It8628E,
    It8631E,
    It8638E,
    It8655E,
    It8665E,
    It8686E,
    It8688E,
    It8689E,
    It8696E,
    It8705F,
    It8712F,
    It8716F,
    It8718F,
    It8720F,
    It8721F,
    It8726F,
    It8728F,
    It8771E,
    It8772E,
    It8790E,
    It8792E,
    It87952E,
    Nct6771F,
    Nct6776F,
    Nct6779D,
    Nct6791D,
    Nct6792D,
    Nct6792DA,
    Nct6793D,
    Nct6795D,
    Nct6796D,
    Nct6796DR,
    Nct6797D,
    Nct6798D,
    Nct6799D,
    Nct6683D,
    Nct6686D,
    Nct6687D,
    W83627HF,
    W83627THF,
    W83687THF,
    W83627EHF,
    W83627DHG,
    W83627DHGP,
    W83667HG,
    W83667HGB,
    F71808E,
    F71862,
    F71869,
    F71869A,
    F71878AD,
    F71882,
    F71889AD,
    F71889ED,
    F71889F,
}

impl Chip {
    /// Marketing name, e.g. "IT8689E", "NCT6798D".
    pub fn name(self) -> String {
        format!("{self:?}").to_ascii_uppercase()
    }

    pub fn family(self) -> Family {
        use Chip::*;
        match self {
            Nct6683D | Nct6686D | Nct6687D => Family::NuvotonEc,
            Nct6771F | Nct6776F | Nct6779D | Nct6791D | Nct6792D | Nct6792DA | Nct6793D | Nct6795D | Nct6796D | Nct6796DR
            | Nct6797D | Nct6798D | Nct6799D => Family::Nuvoton,
            W83627HF | W83627THF | W83687THF | W83627EHF | W83627DHG | W83627DHGP | W83667HG | W83667HGB => Family::Winbond,
            F71808E | F71862 | F71869 | F71869A | F71878AD | F71882 | F71889AD | F71889ED | F71889F => Family::Fintek,
            _ => Family::Ite,
        }
    }
}

/// ITE chip from configuration registers 0x20/0x21 (LibreHardwareMonitor's table).
pub fn ite_chip(id: u16) -> Option<Chip> {
    use Chip::*;
    Some(match id {
        0x8613 => It8613E,
        0x8620 => It8620E,
        0x8625 => It8625E,
        0x8628 => It8628E,
        0x8631 => It8631E,
        0x8638 => It8638E,
        0x8655 => It8655E,
        0x8665 => It8665E,
        0x8686 => It8686E,
        0x8688 => It8688E,
        0x8689 => It8689E,
        0x8696 => It8696E,
        0x8705 => It8705F,
        0x8712 => It8712F,
        0x8716 => It8716F,
        0x8718 => It8718F,
        0x8720 => It8720F,
        0x8721 => It8721F,
        0x8726 => It8726F,
        0x8728 => It8728F,
        0x8771 => It8771E,
        0x8772 => It8772E,
        0x8790 => It8790E,
        0x8733 => It8792E,
        0x8695 => It87952E,
        _ => return None,
    })
}

/// Winbond / Nuvoton / Fintek chip from chip id (0x20) and revision (0x21).
pub fn winbond_fintek_chip(id: u8, rev: u8) -> Option<Chip> {
    use Chip::*;
    let hi = rev & 0xF0;
    Some(match (id, rev) {
        (0x05, 0x41) => F71882,
        (0x06, 0x01) => F71862,
        (0x07, 0x23) => F71889F,
        (0x08, 0x14) => F71869,
        (0x09, 0x01) => F71808E,
        (0x09, 0x09) => F71889ED,
        (0x10, 0x05) => F71889AD,
        (0x10, 0x07) => F71869A,
        (0x11, 0x06) => F71878AD,
        (0x52, 0x17 | 0x3A | 0x41) => W83627HF,
        (0x82, _) if hi == 0x80 => W83627THF,
        (0x85, 0x41) => W83687THF,
        (0x88, _) if hi == 0x50 || hi == 0x60 => W83627EHF,
        (0xA0, _) if hi == 0x20 => W83627DHG,
        (0xA5, _) if hi == 0x10 => W83667HG,
        (0xB0, _) if hi == 0x70 => W83627DHGP,
        (0xB3, _) if hi == 0x50 => W83667HGB,
        (0xB4, _) if hi == 0x70 => Nct6771F,
        (0xC3, _) if hi == 0x30 => Nct6776F,
        (0xC5, _) if hi == 0x60 => Nct6779D,
        (0xC7, 0x32) => Nct6683D,
        (0xC8, 0x03) => Nct6791D,
        (0xC9, 0x11) => Nct6792D,
        (0xC9, 0x13) => Nct6792DA,
        (0xD1, 0x21) => Nct6793D,
        (0xD3, 0x52) => Nct6795D,
        (0xD4, 0x23) => Nct6796D,
        (0xD4, 0x2A) => Nct6796DR,
        (0xD4, 0x51) => Nct6797D,
        (0xD4, 0x2B) => Nct6798D,
        (0xD4, 0x40 | 0x41) => Nct6686D,
        (0xD5, 0x92) => Nct6687D,
        (0xD8, 0x02) => Nct6799D,
        _ => return None,
    })
}

/// Hardware monitor base address from configuration registers 0x60/0x61. Some Fintek chips
/// report it with the index offset (5) already added. `None` for an unusable address.
pub fn valid_base(addr: u16, strip_offset: bool) -> Option<u16> {
    let a = if strip_offset && addr & 0x07 == 0x05 { addr & 0xFFF8 } else { addr };
    (a >= 0x100 && a & 0xF007 == 0).then_some(a)
}

// ── Decoding (pure, unit-tested) ─────────────────────────────────────────────

/// A board temperature we trust: -20..=125 °C. Exactly 0 °C is what open inputs read.
fn temp_ok(t: f32) -> Option<f32> {
    (t.is_finite() && (-20.0..=125.0).contains(&t) && t != 0.0).then_some(t)
}

/// 8-bit signed temperature (ITE, Fintek, NCT byte registers). 0x80 and 0x7F mean "not connected".
pub fn byte_temp(raw: u8) -> Option<f32> {
    if raw == 0x80 || raw == 0x7F {
        return None;
    }
    temp_ok(f32::from(raw as i8))
}

/// Nuvoton / Winbond temperature with a half-degree bit.
pub fn half_temp(raw: u8, half: bool) -> Option<f32> {
    byte_temp(raw).and_then(|t| temp_ok(t + if half { 0.5 } else { 0.0 }))
}

/// ITE 16-bit tachometer count: RPM = 1.35 MHz / (2 × count). 0xFFFF is a stopped fan, very
/// small counts are noise.
pub fn ite_fan16(count: u16) -> Option<u32> {
    (count > 0x3F && count < 0xFFFF).then(|| (1_350_000.0 / (2.0 * f64::from(count))).round() as u32)
}

/// ITE 8-bit tachometer count (IT8705F before version 3, IT8712F before version 8).
pub fn ite_fan8(count: u8, divisor: u32) -> Option<u32> {
    (count > 0 && count < 0xFF && divisor > 0).then(|| (1_350_000.0 / (f64::from(count) * f64::from(divisor))).round() as u32)
}

/// Nuvoton 13-bit fan count (NCT6779D and newer): high byte << 5 | low 5 bits. 0x1FFF is a
/// stopped fan, counts below 0x15 are noise.
pub fn nct_fan13(high: u8, low: u8) -> Option<u32> {
    let count = (u32::from(high) << 5) | u32::from(low & 0x1F);
    (0x15..0x1FFF).contains(&count).then(|| (1_350_000.0 / f64::from(count)).round() as u32)
}

/// Fan speed a chip reports directly in RPM (NCT6771F/6776F, NCT668x); `min` is its lowest valid value.
pub fn fan_rpm(high: u8, low: u8, min: u32) -> Option<u32> {
    let v = (u32::from(high) << 8) | u32::from(low);
    (v > min && v < 0xFFFF).then_some(v)
}

/// Fintek 12-bit fan count: RPM = 1.5 MHz / count. 0x0FFF is a stopped fan.
pub fn fintek_fan(count: u16) -> Option<u32> {
    (count > 0 && count < 0x0FFF).then(|| (1_500_000.0 / f64::from(count)).round() as u32)
}

/// Winbond 8-bit fan count with its divisor bits: RPM = 1.35 MHz / (count × 2^bits).
pub fn winbond_fan(count: u8, div_bits: u32) -> Option<u32> {
    ite_fan8(count, 1u32 << div_bits.min(7))
}

/// ADC reading × LSB × the chip's internal divider. 0 (no input) and 0xFF (over range) are dropped.
pub fn volt(raw: u8, lsb: f32, scale: f32) -> Option<f32> {
    if raw == 0 || raw == 0xFF {
        return None;
    }
    let v = f32::from(raw) * lsb * scale;
    (v.is_finite() && v > 0.0).then_some(v)
}

/// NCT668x monitor value (16-bit, signed, 1/256 °C steps; only the half-degree bit is used).
pub fn nct668x_temp(high: u8, low: u8) -> Option<f32> {
    half_temp(high, low & 0x80 != 0)
}

/// NCT668x voltage: 12 bits in mV (high × 16 + low >> 4); VCC, VSB, AVSB and VBAT are halved
/// inside the chip (Linux `nct6683`).
pub fn nct668x_volt(high: u8, low: u8, src: u8) -> Option<f32> {
    if high == 0 || high == 0xFF {
        return None;
    }
    let scale = if matches!(src, 0x60 | 0x61 | 0x62 | 0x64) { 2.0 } else { 1.0 };
    Some((f32::from(high) * 16.0 + f32::from(low >> 4)) * scale / 1000.0)
}

/// NCT668x monitor channel source names (Linux `nct6683_mon_label`); `None` = disabled/reserved.
pub fn nct668x_label(src: u8) -> Option<String> {
    let s = match src {
        0x01 => "Local".to_string(),
        0x02..=0x04 => format!("Diode {} (current)", src - 0x02),
        0x05..=0x07 => format!("Diode {} (voltage)", src - 0x05),
        0x08..=0x0A => format!("Thermistor {}", src - 0x08 + 14),
        0x0B..=0x18 => format!("Thermistor {}", src - 0x0B),
        0x20..=0x27 => format!("PECI {}.{}", (src - 0x20) % 4, (src - 0x20) / 4),
        0x28..=0x2B => format!("PECI DIMM {}", src - 0x28),
        0x30 => "PCH CPU".to_string(),
        0x31 => "PCH chip".to_string(),
        0x32 => "PCH chip CPU max".to_string(),
        0x33 => "PCH MCH".to_string(),
        0x34..=0x37 => format!("PCH DIMM {}", src - 0x34),
        0x38..=0x3D => format!("SMBus {}", src - 0x38),
        0x3E..=0x41 => format!("DIMM {}", src - 0x3E),
        0x42..=0x48 => format!("AMD TSI {:02X}h", 0x90 + 2 * (src - 0x42)),
        0x49 => "AMD TSI 9Dh".to_string(),
        0x60 => "VCC".to_string(),
        0x61 => "VSB".to_string(),
        0x62 => "AVSB".to_string(),
        0x63 => "VTT".to_string(),
        0x64 => "VBAT".to_string(),
        0x65 => "VREF".to_string(),
        0x66..=0x76 => format!("VIN{}", src - 0x66),
        // 0x50..0x57 are virtual values written by firmware, not measurements.
        _ => return None,
    };
    Some(s)
}

/// NCT6779D+ temperature source names (Linux `nct6798_temp_label`); `None` = skip the source
/// (disabled, virtual, or unknown).
pub fn nct_temp_label(src: u8) -> Option<&'static str> {
    Some(match src {
        1 => "SYSTIN",
        2 => "CPUTIN",
        3 => "AUXTIN0",
        4 => "AUXTIN1",
        5 => "AUXTIN2",
        6 => "AUXTIN3",
        7 => "AUXTIN4",
        8 => "SMBus master 0",
        9 => "SMBus master 1",
        16 => "PECI agent 0",
        17 => "PECI agent 1",
        18 => "PCH CPU max",
        19 => "PCH chip",
        20 => "PCH CPU",
        21 => "PCH MCH",
        22 => "Agent 0 DIMM 0",
        23 => "Agent 0 DIMM 1",
        24 => "Agent 1 DIMM 0",
        25 => "Agent 1 DIMM 1",
        26 => "Byte temp 0",
        27 => "Byte temp 1",
        _ => return None,
    })
}

/// Label and internal divider of voltage input `i` for Nuvoton NCT6779D+ (Linux `nct6775`).
pub fn nct_volt_meta(i: usize, nct6798: bool) -> (String, f32) {
    let label = match i {
        0 => Some("Vcore"),
        2 => Some("AVSB"),
        3 => Some("3VCC"),
        7 => Some("3VSB"),
        8 => Some("VBAT"),
        9 => Some("VTT"),
        _ => None,
    };
    let doubled = matches!(i, 2 | 3 | 7 | 8) || (nct6798 && matches!(i, 9..=11));
    (label.map_or_else(|| numbered("Voltage", i), str::to_string), if doubled { 2.0 } else { 1.0 })
}

/// Label and internal divider for W83627EHF-style inputs (W83627EHF/DHG, W83667HG, NCT6771F/6776F).
pub fn ehf_volt_meta(i: usize) -> (String, f32) {
    match i {
        0 => ("Vcore".into(), 1.0),
        2 => ("AVCC".into(), 2.0),
        3 => ("3VCC".into(), 2.0),
        7 => ("3VSB".into(), 2.0),
        8 => ("VBAT".into(), 2.0),
        _ => (numbered("Voltage", i), 1.0),
    }
}

/// Label and internal divider of ITE input `i`. Chips with the newer ADC halve 3VSB (in7), VBAT
/// (in8) and AVCC3 (in9) inside the chip (Linux `it87`).
pub fn ite_volt_meta(i: usize, newer_adc: bool, avcc3: bool) -> (String, f32) {
    match i {
        0 => ("Vcore".into(), 1.0),
        7 if newer_adc => ("3VSB".into(), 2.0),
        8 if newer_adc => ("VBAT".into(), 2.0),
        8 => ("VBAT".into(), 1.0),
        9 if avcc3 => ("AVCC3".into(), 2.0),
        _ => (numbered("Voltage", i), 1.0),
    }
}

fn numbered(kind: &str, i: usize) -> String {
    format!("{kind} {}", i + 1)
}

/// What an ITE chip has (counts from LibreHardwareMonitor, ADC steps from Linux `it87` where it
/// knows the chip).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IteSpec {
    pub volts: usize,
    pub temps: usize,
    pub fans: usize,
    /// ADC step in volts.
    pub lsb: f32,
    /// Bank bits in register 0x06 must be 0 to read bank 0 (we never switch banks).
    pub banked: bool,
    /// Sixth fan at 0x93/0x94 instead of 0x4C/0x4D.
    pub alt6: bool,
    pub avcc3: bool,
}

pub fn ite_spec(chip: Chip) -> IteSpec {
    use Chip::*;
    let (volts, temps, fans) = match chip {
        It8613E => (10, 4, 5),
        It8625E => (7, 3, 6),
        It8628E | It8686E | It8688E | It8689E | It8696E => (10, 6, 6),
        It8631E | It8638E => (9, 2, 2),
        It8655E => (9, 6, 3),
        It8665E => (9, 6, 6),
        It8705F | It8792E | It87952E => (9, 3, 3),
        _ => (9, 3, 5),
    };
    let lsb = match chip {
        It8613E | It8625E => 0.011,
        It8655E | It8665E | It8792E | It87952E => 0.0109,
        It8620E | It8628E | It8631E | It8638E | It8686E | It8688E | It8689E | It8696E | It8721F | It8728F | It8771E
        | It8772E | It8790E => 0.012,
        _ => 0.016,
    };
    IteSpec {
        volts,
        temps,
        fans,
        lsb,
        banked: matches!(chip, It8655E | It8665E | It8689E),
        alt6: matches!(chip, It8625E | It8665E),
        avcc3: matches!(chip, It8613E | It8689E),
    }
}

// ── PawnIO LpcIO access ──────────────────────────────────────────────────────

/// One LpcIO module handle bound to one Super I/O slot.
struct Lpc {
    m: Module,
    /// 0x2E or 0x4E; the data port is `port + 1`.
    port: u16,
}

impl Lpc {
    fn open(slot: u8) -> std::result::Result<Self, DriverState> {
        let m = Module::open(MOD_LPCIO)?;
        m.exec("ioctl_select_slot", &[u64::from(slot)], 0).ok_or(DriverState::CannotOpen)?;
        Ok(Lpc { m, port: if slot == 0 { 0x2E } else { 0x4E } })
    }

    fn inb(&self, port: u16) -> Option<u8> {
        self.m.one("ioctl_pio_inb", &[u64::from(port)]).map(|v| v as u8)
    }

    fn outb(&self, port: u16, value: u8) -> Option<()> {
        self.m.exec("ioctl_pio_outb", &[u64::from(port), u64::from(value)], 0).map(|_| ())
    }

    fn sio_inb(&self, reg: u8) -> Option<u8> {
        self.m.one("ioctl_superio_inb", &[u64::from(reg)]).map(|v| v as u8)
    }

    fn sio_inw(&self, reg: u8) -> Option<u16> {
        self.m.one("ioctl_superio_inw", &[u64::from(reg)]).map(|v| v as u16)
    }

    /// Only used for the logical device select (0x07) and the ITE exit key (0x02).
    fn sio_outb(&self, reg: u8, value: u8) -> Option<()> {
        self.m.exec("ioctl_superio_outb", &[u64::from(reg), u64::from(value)], 0).map(|_| ())
    }

    fn find_bars(&self) -> Option<()> {
        self.m.exec("ioctl_find_bars", &[], 0).map(|_| ())
    }
}

/// The ISA bus mutex every sensor tool takes before Super I/O accesses.
struct IsaLock(windows::Win32::Foundation::HANDLE);

impl IsaLock {
    fn take(timeout_ms: u32) -> Option<Self> {
        use windows::core::w;
        use windows::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        let h = unsafe { CreateMutexW(None, false, w!("Global\\Access_ISABUS.HTP.Method")) }.ok()?;
        let w = unsafe { WaitForSingleObject(h, timeout_ms) };
        if w == WAIT_OBJECT_0 || w == WAIT_ABANDONED {
            Some(IsaLock(h))
        } else {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(h);
            }
            None
        }
    }
}

impl Drop for IsaLock {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Threading::ReleaseMutex(self.0);
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

// ── Detection ────────────────────────────────────────────────────────────────

/// A detected chip with its own module handle.
struct Found {
    chip: Chip,
    lpc: Lpc,
    /// Hardware monitor I/O base.
    base: u16,
    /// ITE chip version (register 0x22, low nibble).
    version: u8,
}

/// Winbond / Nuvoton / Fintek: key 0x87 0x87, exit 0xAA.
fn probe_winbond_fintek(l: &Lpc) -> Option<(Chip, u16, u8)> {
    let p = l.port;
    l.outb(p, 0x87)?;
    l.outb(p, 0x87)?;
    let id = l.sio_inb(0x20)?;
    let rev = l.sio_inb(0x21)?;
    let Some(chip) = winbond_fintek_chip(id, rev) else {
        if id != 0 && id != 0xFF {
            let _ = l.outb(p, 0xAA);
        }
        return None;
    };
    let fintek = chip.family() == Family::Fintek;
    let inner = || -> Option<(u16, u16, u16)> {
        l.find_bars()?;
        l.sio_outb(0x07, if fintek { 0x04 } else { 0x0B })?;
        let a = l.sio_inw(0x60)?;
        std::thread::sleep(Duration::from_millis(1));
        let v = l.sio_inw(0x60)?;
        Some((a, v, l.sio_inw(0x23)?))
    };
    let r = inner();
    let _ = l.outb(p, 0xAA);
    let (a, v, vendor) = r?;
    if a != v || (fintek && vendor != 0x1934) {
        return None;
    }
    Some((chip, valid_base(a, true)?, 0))
}

/// ITE: key 0x87 0x01 0x55 0x55 (0xAA last on 0x4E), exit by writing 2 to register 0x02. As in
/// LibreHardwareMonitor, a second chip at 0x4E that is already in configuration mode is read as
/// is and left in it (re-entering makes the IT8792E report a wrong id).
fn probe_ite(l: &Lpc) -> Option<(Chip, u16, u8)> {
    let p = l.port;
    let mut id = if p == 0x4E { l.sio_inw(0x20)? } else { 0xFFFF };
    if id == 0xFFFF {
        for key in [0x87, 0x01, 0x55, if p == 0x4E { 0xAA } else { 0x55 }] {
            l.outb(p, key)?;
        }
        id = l.sio_inw(0x20)?;
    }
    let exit = || {
        if p != 0x4E {
            let _ = l.sio_outb(0x02, 0x02);
        }
    };
    let Some(chip) = ite_chip(id) else {
        if id != 0 && id != 0xFFFF {
            exit();
        }
        return None;
    };
    let inner = || -> Option<(u16, u16, u8)> {
        l.find_bars()?;
        l.sio_outb(0x07, 0x04)?;
        let a = l.sio_inw(0x60)?;
        std::thread::sleep(Duration::from_millis(1));
        let v = l.sio_inw(0x60)?;
        Some((a, v, l.sio_inb(0x22)? & 0x0F))
    };
    let r = inner();
    exit();
    let (a, v, version) = r?;
    if a != v {
        return None;
    }
    Some((chip, valid_base(a, false)?, version))
}

/// Check that the hardware monitor really answers at `base` (vendor id / configuration).
fn monitor_answers(f: &Found) -> Option<bool> {
    let (l, b) = (&f.lpc, f.base);
    Some(match f.chip.family() {
        Family::Ite => {
            let rd = |reg: u8| -> Option<u8> {
                l.outb(b + 5, reg)?;
                l.inb(b + 6)
            };
            let vendor = rd(0x58)?;
            let config = rd(0x00)?;
            matches!(vendor, 0x90 | 0x7F) && (config & 0x10 != 0 || matches!(f.chip, Chip::It8655E | Chip::It8665E))
        }
        Family::Nuvoton | Family::Winbond => {
            // A locked NCT679x I/O space also fails here; we do not unlock it.
            let hi = banked(l, b, 0x80, 0x4F)?;
            let lo = banked(l, b, 0x00, 0x4F)?;
            ((u16::from(hi) << 8) | u16::from(lo)) == 0x5CA3
        }
        Family::NuvotonEc | Family::Fintek => true,
    })
}

/// Find the chips on both slots. `Ok(None)` when the ISA bus was busy (try again later).
fn detect() -> std::result::Result<Option<Vec<Found>>, DriverState> {
    let first = Lpc::open(0)?;
    let Some(_isa) = IsaLock::take(100) else {
        return Ok(None);
    };
    let mut found = Vec::new();
    let mut next = Some(first);
    for slot in 0..2u8 {
        let lpc = match next.take() {
            Some(l) => l,
            None => match Lpc::open(slot) {
                Ok(l) => l,
                Err(_) => continue,
            },
        };
        let Some((chip, base, version)) = probe_winbond_fintek(&lpc).or_else(|| probe_ite(&lpc)) else {
            continue;
        };
        let f = Found { chip, lpc, base, version };
        if monitor_answers(&f) == Some(true) {
            found.push(f);
        }
    }
    Ok(Some(found))
}

// ── Reading ──────────────────────────────────────────────────────────────────

enum Outcome {
    Read(BoardSensors),
    /// The chip asked us to come back later (bank switched by another tool, EC window held).
    Busy,
    /// An access failed (driver gone, ports refused).
    Failed,
}

/// Nuvoton / Winbond banked register: bank select 0x4E, then the index.
fn banked(l: &Lpc, base: u16, bank: u8, reg: u8) -> Option<u8> {
    l.outb(base + 5, 0x4E)?;
    l.outb(base + 6, bank)?;
    l.outb(base + 5, reg)?;
    l.inb(base + 6)
}

fn read_ite(f: &Found) -> Outcome {
    let (l, b, chip) = (&f.lpc, f.base, f.chip);
    let spec = ite_spec(chip);
    let io_ok = Cell::new(true);
    // ITE reads back the index to confirm the value (the IT8688E does not).
    let rd = |reg: u8| -> Option<u8> {
        let r = (|| {
            l.outb(b + 5, reg)?;
            let v = l.inb(b + 6)?;
            Some((v, l.inb(b + 5)?))
        })();
        match r {
            None => {
                io_ok.set(false);
                None
            }
            Some((v, back)) => (back == reg || chip == Chip::It8688E).then_some(v),
        }
    };
    if spec.banked && rd(0x06).is_none_or(|bank| bank & 0x60 != 0) {
        return if io_ok.get() { Outcome::Busy } else { Outcome::Failed };
    }
    let mut s = BoardSensors::default();
    let newer_adc = spec.lsb < 0.016;
    const VIN: [u8; 10] = [0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x2F];
    for (i, &reg) in VIN.iter().enumerate().take(spec.volts) {
        let (label, scale) = ite_volt_meta(i, newer_adc, spec.avcc3);
        if let Some(v) = rd(reg).and_then(|raw| volt(raw, spec.lsb, scale)) {
            s.volts.push((label, v));
        }
    }
    for i in 0..spec.temps.min(6) {
        if let Some(t) = rd(0x29 + i as u8).and_then(byte_temp) {
            s.temps.push((numbered("Temperature", i), t));
        }
    }
    const FAN_LO: [u8; 6] = [0x0D, 0x0E, 0x0F, 0x80, 0x82, 0x4C];
    const FAN_HI: [u8; 6] = [0x18, 0x19, 0x1A, 0x81, 0x83, 0x4D];
    let fan16 = !(chip == Chip::It8705F && f.version < 3) && !(chip == Chip::It8712F && f.version < 8);
    if fan16 {
        // Fans 4–6 have enable bits; a fan whose bit is unreadable is left out.
        let modes = rd(0x0C);
        let enabled = |i: usize| -> bool {
            match i {
                3 => modes.is_some_and(|m| m & 0x10 != 0),
                4 => modes.is_some_and(|m| m & 0x20 != 0),
                5 if chip == Chip::It8665E => rd(0x0B).is_some_and(|m| m & 0x08 != 0),
                5 => modes.is_some_and(|m| m & 0x04 != 0),
                _ => true,
            }
        };
        for i in 0..spec.fans {
            if !enabled(i) {
                continue;
            }
            let (lo, hi) = if i == 5 && spec.alt6 { (0x93, 0x94) } else { (FAN_LO[i], FAN_HI[i]) };
            let (Some(lo), Some(hi)) = (rd(lo), rd(hi)) else { continue };
            if let Some(rpm) = ite_fan16(u16::from(lo) | (u16::from(hi) << 8)) {
                s.fans.push((numbered("Fan", i), rpm));
            }
        }
    } else {
        let divisors = rd(0x0B);
        for (i, &reg) in FAN_LO.iter().enumerate().take(spec.fans) {
            let divisor = if i < 2 {
                let Some(d) = divisors else { continue };
                1u32 << ((d >> (3 * i)) & 0x7)
            } else {
                2
            };
            if let Some(rpm) = rd(reg).and_then(|c| ite_fan8(c, divisor)) {
                s.fans.push((numbered("Fan", i), rpm));
            }
        }
    }
    if io_ok.get() {
        Outcome::Read(s)
    } else {
        Outcome::Failed
    }
}

/// A Nuvoton temperature slot: value register, optional half-degree bit, source select register.
struct TempSlot {
    reg: u16,
    half: Option<(u16, u8)>,
    src: u16,
}

const fn ts(reg: u16, half: Option<(u16, u8)>, src: u16) -> TempSlot {
    TempSlot { reg, half, src }
}

/// NCT6771F/6776F (LibreHardwareMonitor / Linux `nct6775`).
const NCT_OLD_SLOTS: [TempSlot; 9] = [
    ts(0x027, None, 0x621),
    ts(0x073, Some((0x074, 7)), 0x100),
    ts(0x075, Some((0x076, 7)), 0x200),
    ts(0x077, Some((0x078, 7)), 0x300),
    ts(0x150, Some((0x151, 7)), 0x622),
    ts(0x250, Some((0x251, 7)), 0x623),
    ts(0x62B, None, 0x624),
    ts(0x62C, None, 0x625),
    ts(0x62D, None, 0x626),
];

/// NCT6779D.
const NCT6779_SLOTS: [TempSlot; 7] = [
    ts(0x027, None, 0x621),
    ts(0x073, Some((0x074, 7)), 0x100),
    ts(0x075, Some((0x076, 7)), 0x200),
    ts(0x077, Some((0x078, 7)), 0x300),
    ts(0x079, Some((0x07A, 7)), 0x800),
    ts(0x07B, Some((0x07C, 7)), 0x900),
    ts(0x150, Some((0x151, 7)), 0x622),
];

/// NCT6791D–NCT6799D; the last slot (TSENSOR) only on NCT6798D/6799D.
const NCT679X_SLOTS: [TempSlot; 16] = [
    ts(0x073, Some((0x074, 7)), 0x100),
    ts(0x075, Some((0x076, 7)), 0x200),
    ts(0x077, Some((0x078, 7)), 0x300),
    ts(0x079, Some((0x07A, 7)), 0x800),
    ts(0x07B, Some((0x07C, 7)), 0x900),
    ts(0x07D, Some((0x07E, 7)), 0xA00),
    ts(0x4A0, Some((0x49E, 6)), 0xB00),
    ts(0x027, None, 0x621),
    ts(0x150, Some((0x151, 7)), 0x622),
    ts(0x670, None, 0xC26),
    ts(0x672, None, 0xC27),
    ts(0x674, None, 0xC28),
    ts(0x676, None, 0xC29),
    ts(0x678, None, 0xC2A),
    ts(0x67A, None, 0xC2B),
    ts(0x4A2, Some((0x4A1, 7)), 0xC00),
];

fn read_nuvoton(f: &Found) -> Outcome {
    use Chip::*;
    let (l, b, chip) = (&f.lpc, f.base, f.chip);
    let io_ok = Cell::new(true);
    let rd = |addr: u16| -> Option<u8> {
        let v = banked(l, b, (addr >> 8) as u8, addr as u8);
        if v.is_none() {
            io_ok.set(false);
        }
        v
    };
    let old = matches!(chip, Nct6771F | Nct6776F);
    let nct6798 = matches!(chip, Nct6798D | Nct6799D);
    let mut s = BoardSensors::default();
    let vbat_on = rd(0x5D).is_some_and(|v| v & 1 != 0);

    if old {
        const VIN: [u16; 9] = [0x020, 0x021, 0x022, 0x023, 0x024, 0x025, 0x026, 0x550, 0x551];
        for (i, &reg) in VIN.iter().enumerate() {
            if i == 8 && !vbat_on {
                continue;
            }
            let (label, scale) = ehf_volt_meta(i);
            if let Some(v) = rd(reg).and_then(|raw| volt(raw, 0.008, scale)) {
                s.volts.push((label, v));
            }
        }
    } else {
        for i in 0..15usize {
            if i == 8 && !vbat_on {
                continue;
            }
            let (label, scale) = nct_volt_meta(i, nct6798);
            if let Some(v) = rd(0x480 + i as u16).and_then(|raw| volt(raw, 0.008, scale)) {
                s.volts.push((label, v));
            }
        }
    }

    let slots: &[TempSlot] = match chip {
        Nct6771F | Nct6776F => &NCT_OLD_SLOTS,
        Nct6779D => &NCT6779_SLOTS,
        _ if nct6798 => &NCT679X_SLOTS,
        _ => &NCT679X_SLOTS[..15],
    };
    // Several slots can show the same source; the first valid one wins.
    let mut seen = 0u64;
    for slot in slots {
        let Some(src) = rd(slot.src).map(|v| v & 0x1F) else { continue };
        if src == 0 || seen & (1 << src) != 0 {
            continue;
        }
        let label = if old {
            Some(numbered("Temperature", s.temps.len()))
        } else {
            nct_temp_label(src).map(str::to_string)
        };
        let Some(label) = label else { continue };
        let Some(raw) = rd(slot.reg) else { continue };
        let half = match slot.half {
            Some((r, bit)) => rd(r).is_some_and(|v| (v >> bit) & 1 != 0),
            None => false,
        };
        if let Some(t) = half_temp(raw, half) {
            seen |= 1 << src;
            s.temps.push((label, t));
        }
    }

    if old {
        let (n, min) = if chip == Nct6771F { (4, 20) } else { (5, 164) };
        for i in 0..n {
            let reg = 0x656 + 2 * i as u16;
            let (Some(hi), Some(lo)) = (rd(reg), rd(reg + 1)) else { continue };
            if let Some(rpm) = fan_rpm(hi, lo, min) {
                s.fans.push((numbered("Fan", i), rpm));
            }
        }
    } else {
        const FAN: [u16; 7] = [0x4B0, 0x4B2, 0x4B4, 0x4B6, 0x4B8, 0x4BA, 0x4CC];
        let n = match chip {
            Nct6779D => 5,
            Nct6796DR | Nct6797D | Nct6798D | Nct6799D => 7,
            _ => 6,
        };
        for (i, &reg) in FAN.iter().enumerate().take(n) {
            let (Some(hi), Some(lo)) = (rd(reg), rd(reg + 1)) else { continue };
            if let Some(rpm) = nct_fan13(hi, lo) {
                s.fans.push((numbered("Fan", i), rpm));
            }
        }
    }
    if io_ok.get() {
        Outcome::Read(s)
    } else {
        Outcome::Failed
    }
}

/// NCT6683D/6686D/6687D, after Linux `nct6683`: the registers sit behind a page window
/// (base+4 page, +5 index, +6 data) that the board's EC also uses. Page 0xFF means free; when it
/// stays taken the read is skipped (never forced).
fn read_nuvoton_ec(f: &Found) -> Outcome {
    let (l, b) = (&f.lpc, f.base);
    let busy = Cell::new(false);
    let io_ok = Cell::new(true);
    let rd = |addr: u16| -> Option<u8> {
        if busy.get() || !io_ok.get() {
            return None;
        }
        let r = (|| -> Option<Option<u8>> {
            let t = Instant::now();
            while l.inb(b + 4)? != 0xFF {
                if t.elapsed() >= Duration::from_millis(20) {
                    return Some(None);
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            l.outb(b + 4, (addr >> 8) as u8)?;
            l.outb(b + 5, addr as u8)?;
            let v = l.inb(b + 6)?;
            l.outb(b + 4, 0xFF)?;
            Some(Some(v))
        })();
        match r {
            None => {
                io_ok.set(false);
                None
            }
            Some(None) => {
                busy.set(true);
                None
            }
            Some(v) => v,
        }
    };
    let mut s = BoardSensors::default();
    // Bit 7 of 0x180 = monitoring started; the firmware sets it, we do not.
    let started = rd(0x180).is_some_and(|v| v & 0x80 != 0);
    if started {
        for ch in 0..32u16 {
            let Some(src) = rd(0x1A0 + ch).map(|v| v & 0x7F) else { continue };
            let Some(label) = nct668x_label(src) else { continue };
            let (Some(hi), Some(lo)) = (rd(0x100 + 2 * ch), rd(0x101 + 2 * ch)) else { continue };
            if src < 0x60 {
                if let Some(t) = nct668x_temp(hi, lo) {
                    s.temps.push((label, t));
                }
            } else if let Some(v) = nct668x_volt(hi, lo, src) {
                s.volts.push((label, v));
            }
        }
        for i in 0..16u16 {
            // Bit 7 of the fan input configuration = the input is used.
            if !rd(0x1C0 + i).is_some_and(|v| v & 0x80 != 0) {
                continue;
            }
            let (Some(hi), Some(lo)) = (rd(0x140 + 2 * i), rd(0x141 + 2 * i)) else { continue };
            if let Some(rpm) = fan_rpm(hi, lo, 0) {
                s.fans.push((numbered("Fan", i as usize), rpm));
            }
        }
    }
    if !io_ok.get() {
        Outcome::Failed
    } else if busy.get() {
        Outcome::Busy
    } else {
        Outcome::Read(s)
    }
}

fn read_winbond(f: &Found) -> Outcome {
    use Chip::*;
    let (l, b, chip) = (&f.lpc, f.base, f.chip);
    let io_ok = Cell::new(true);
    let rd = |bank: u8, reg: u8| -> Option<u8> {
        let v = banked(l, b, bank, reg);
        if v.is_none() {
            io_ok.set(false);
        }
        v
    };
    let hf = matches!(chip, W83627HF | W83627THF | W83687THF);
    let mut s = BoardSensors::default();

    // (bank, register); VBAT is bank 5 register 0x51.
    let vin: &[(u8, u8)] = match chip {
        W83627EHF => &[(0, 0x20), (0, 0x21), (0, 0x22), (0, 0x23), (0, 0x24), (0, 0x25), (0, 0x26), (5, 0x50), (5, 0x51), (5, 0x52)],
        W83627DHG | W83627DHGP | W83667HG | W83667HGB => {
            &[(0, 0x20), (0, 0x21), (0, 0x22), (0, 0x23), (0, 0x24), (0, 0x25), (0, 0x26), (5, 0x50), (5, 0x51)]
        }
        _ => &[(0, 0x20), (0, 0x21), (0, 0x22), (0, 0x23), (0, 0x24), (5, 0x50), (5, 0x51)],
    };
    let vbat_on = rd(0, 0x5D).is_some_and(|v| v & 1 != 0);
    let vrm9 = hf && rd(0, 0x18).is_some_and(|v| v & 1 != 0);
    for (i, &(bank, reg)) in vin.iter().enumerate() {
        if (bank, reg) == (5, 0x51) && !vbat_on {
            continue;
        }
        let Some(raw) = rd(bank, reg) else { continue };
        let reading = if hf {
            let label = if i == 0 { "Vcore".to_string() } else { numbered("Voltage", i) };
            let v = if i == 0 && vrm9 && raw != 0 && raw != 0xFF {
                Some(0.004_88 * f32::from(raw) + 0.69)
            } else {
                volt(raw, 0.016, 1.0)
            };
            v.map(|v| (label, v))
        } else {
            let (label, scale) = ehf_volt_meta(i);
            volt(raw, 0.008, scale).map(|v| (label, v))
        };
        if let Some(r) = reading {
            s.volts.push(r);
        }
    }

    // Temperatures: CPUTIN (bank 1), AUXTIN (bank 2), SYSTIN (bank 0); a PECI-routed input is skipped.
    let peci = match chip {
        W83667HG | W83667HGB => rd(0, 0x49).map(|v| [v & 0x04 != 0, v & 0x40 != 0, false]),
        W83627DHG | W83627DHGP => rd(0, 0x49).map(|v| [v & 0x07 != 0, v & 0x70 != 0, false]),
        _ => Some([false; 3]),
    };
    if let Some(peci) = peci {
        for (i, (bank, label)) in [(1u8, "CPUTIN"), (2, "AUXTIN"), (0, "SYSTIN")].into_iter().enumerate() {
            if peci[i] {
                continue;
            }
            let reg = if bank == 0 { 0x27 } else { 0x50 };
            let Some(raw) = rd(bank, reg) else { continue };
            let half = bank > 0 && rd(bank, reg + 1).is_some_and(|v| v & 0x80 != 0);
            if let Some(t) = half_temp(raw, half) {
                s.temps.push((label.to_string(), t));
            }
        }
    }

    // Fans: count with the divisor bits the chip already uses (we never change them).
    const BIT_REGS: [u8; 5] = [0x47, 0x4B, 0x4C, 0x59, 0x5D];
    const DIV0: [u32; 5] = [36, 38, 30, 8, 10];
    const DIV1: [u32; 5] = [37, 39, 31, 9, 11];
    const DIV2: [u32; 5] = [5, 6, 7, 23, 15];
    const TACH: [(u8, u8); 5] = [(0, 0x28), (0, 0x29), (0, 0x2A), (0, 0x3F), (5, 0x53)];
    let mut bits = Some(0u64);
    for r in BIT_REGS {
        bits = bits.zip(rd(0, r)).map(|(b, v)| (b << 8) | u64::from(v));
    }
    if let Some(bits) = bits {
        let n = if hf { 3 } else { 5 };
        for (i, &(bank, reg)) in TACH.iter().enumerate().take(n) {
            let bit = |k: u32| ((bits >> k) & 1) as u32;
            let div_bits = (bit(DIV2[i]) << 2) | (bit(DIV1[i]) << 1) | bit(DIV0[i]);
            if let Some(rpm) = rd(bank, reg).and_then(|c| winbond_fan(c, div_bits)) {
                s.fans.push((numbered("Fan", i), rpm));
            }
        }
    }
    if io_ok.get() {
        Outcome::Read(s)
    } else {
        Outcome::Failed
    }
}

fn read_fintek(f: &Found) -> Outcome {
    let (l, b, chip) = (&f.lpc, f.base, f.chip);
    let io_ok = Cell::new(true);
    let rd = |reg: u8| -> Option<u8> {
        let v = (|| {
            l.outb(b + 5, reg)?;
            l.inb(b + 6)
        })();
        if v.is_none() {
            io_ok.set(false);
        }
        v
    };
    let mut s = BoardSensors::default();
    // Fintek inputs: 8 mV steps; which pin is which depends on the board, so labels stay generic.
    for i in 0..9u8 {
        if chip == Chip::F71808E && i == 6 {
            continue;
        }
        if let Some(v) = rd(0x20 + i).and_then(|raw| volt(raw, 0.008, 1.0)) {
            s.volts.push((numbered("Voltage", usize::from(i)), v));
        }
    }
    let temps = if chip == Chip::F71808E { 2 } else { 3 };
    for i in 0..temps {
        if let Some(t) = rd(0x72 + 2 * i).and_then(byte_temp) {
            s.temps.push((numbered("Temperature", usize::from(i)), t));
        }
    }
    let fans = if chip == Chip::F71882 { 4 } else { 3 };
    for i in 0..fans {
        let reg = 0xA0 + 16 * i;
        let (Some(hi), Some(lo)) = (rd(reg), rd(reg + 1)) else { continue };
        if let Some(rpm) = fintek_fan((u16::from(hi) << 8) | u16::from(lo)) {
            s.fans.push((numbered("Fan", usize::from(i)), rpm));
        }
    }
    if io_ok.get() {
        Outcome::Read(s)
    } else {
        Outcome::Failed
    }
}

fn read_chip(f: &Found) -> Outcome {
    match f.chip.family() {
        Family::Ite => read_ite(f),
        Family::Nuvoton => read_nuvoton(f),
        Family::NuvotonEc => read_nuvoton_ec(f),
        Family::Winbond => read_winbond(f),
        Family::Fintek => read_fintek(f),
    }
}

fn chip_names(chips: &[Found]) -> Option<String> {
    (!chips.is_empty()).then(|| chips.iter().map(|f| f.chip.name()).collect::<Vec<_>>().join(" + "))
}

/// All chips in one go under the ISA lock; labels get the chip name when there are two.
fn read_all(chips: &[Found]) -> Outcome {
    let Some(_isa) = IsaLock::take(50) else {
        return Outcome::Busy;
    };
    let mut all = BoardSensors { chip: chip_names(chips).unwrap_or_default(), ..Default::default() };
    let prefix = chips.len() > 1;
    for f in chips {
        let s = match read_chip(f) {
            Outcome::Read(s) => s,
            other => return other,
        };
        let name = |label: String| if prefix { format!("{} {label}", f.chip.name()) } else { label };
        all.temps.extend(s.temps.into_iter().map(|(l, v)| (name(l), v)));
        all.fans.extend(s.fans.into_iter().map(|(l, v)| (name(l), v)));
        all.volts.extend(s.volts.into_iter().map(|(l, v)| (name(l), v)));
    }
    Outcome::Read(all)
}

// ── Cached driver ────────────────────────────────────────────────────────────

struct Slot {
    chips: Vec<Found>,
    /// Detection ran with the driver open (an empty `chips` then means "no supported chip").
    detected: bool,
    /// Reads in a row that failed; the chips are detected again after a few.
    failures: u32,
    state: DriverState,
    tried: Option<Instant>,
}

static SLOT: Mutex<Slot> =
    Mutex::new(Slot { chips: Vec::new(), detected: false, failures: 0, state: DriverState::NotInstalled, tried: None });

/// Detect once; retry every 30 s while PawnIO cannot be opened (so installing it while WinBlast0
/// runs starts working without a restart).
fn ensure(slot: &mut Slot) {
    if slot.detected || slot.tried.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
        return;
    }
    match detect() {
        Ok(Some(chips)) => {
            slot.tried = Some(Instant::now());
            slot.chips = chips;
            slot.detected = true;
            slot.state = DriverState::Ready;
        }
        // ISA bus busy: try again at the next call.
        Ok(None) => slot.state = DriverState::Ready,
        Err(e) => {
            slot.tried = Some(Instant::now());
            slot.state = e;
        }
    }
}

/// Board temperatures, fans and voltages. `None` when PawnIO is missing, WinBlast0 is not
/// elevated, no supported chip was found, or the bus was busy this time.
pub fn read() -> Option<BoardSensors> {
    let mut slot = SLOT.lock().unwrap_or_else(|p| p.into_inner());
    ensure(&mut slot);
    if slot.chips.is_empty() {
        return None;
    }
    match read_all(&slot.chips) {
        Outcome::Read(s) => {
            slot.failures = 0;
            Some(s)
        }
        Outcome::Busy => None,
        Outcome::Failed => {
            slot.failures += 1;
            if slot.failures >= 10 {
                slot.chips.clear();
                slot.detected = false;
                slot.failures = 0;
            }
            None
        }
    }
}

/// Name of the detected chip(s), e.g. "IT8689E".
pub fn chip_name() -> Option<String> {
    let mut slot = SLOT.lock().unwrap_or_else(|p| p.into_inner());
    ensure(&mut slot);
    chip_names(&slot.chips)
}

/// State of the PawnIO route (detects the chip if it was never tried).
pub fn state() -> DriverState {
    let mut slot = SLOT.lock().unwrap_or_else(|p| p.into_inner());
    ensure(&mut slot);
    slot.state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ite_ids() {
        assert_eq!(ite_chip(0x8689), Some(Chip::It8689E));
        assert_eq!(Chip::It8689E.name(), "IT8689E");
        assert_eq!(Chip::It8689E.family(), Family::Ite);
        assert_eq!(ite_chip(0x8733), Some(Chip::It8792E));
        assert_eq!(Chip::It87952E.name(), "IT87952E");
        assert_eq!(ite_chip(0x1234), None);
        assert_eq!(ite_chip(0xFFFF), None);
        let s = ite_spec(Chip::It8689E);
        assert_eq!((s.volts, s.temps, s.fans), (10, 6, 6));
        assert!(s.banked && s.avcc3 && !s.alt6);
        assert!((s.lsb - 0.012).abs() < 1e-6);
    }

    #[test]
    fn nuvoton_fintek_winbond_ids() {
        assert_eq!(winbond_fintek_chip(0xD4, 0x2B), Some(Chip::Nct6798D));
        assert_eq!(Chip::Nct6798D.name(), "NCT6798D");
        assert_eq!(Chip::Nct6798D.family(), Family::Nuvoton);
        assert_eq!(winbond_fintek_chip(0xD5, 0x92), Some(Chip::Nct6687D));
        assert_eq!(Chip::Nct6687D.family(), Family::NuvotonEc);
        assert_eq!(winbond_fintek_chip(0x05, 0x41), Some(Chip::F71882));
        assert_eq!(Chip::F71882.name(), "F71882");
        assert_eq!(Chip::F71882.family(), Family::Fintek);
        assert_eq!(winbond_fintek_chip(0xA0, 0x23), Some(Chip::W83627DHG));
        assert_eq!(Chip::W83627DHG.family(), Family::Winbond);
        // Unknown revision, empty bus, unsupported chips.
        assert_eq!(winbond_fintek_chip(0xD4, 0x99), None);
        assert_eq!(winbond_fintek_chip(0xFF, 0xFF), None);
        assert_eq!(winbond_fintek_chip(0x00, 0x00), None);
        assert_eq!(winbond_fintek_chip(0x05, 0x07), None); // F71858: not supported
    }

    #[test]
    fn base_address() {
        assert_eq!(valid_base(0x0A40, false), Some(0x0A40));
        assert_eq!(valid_base(0x0295, true), Some(0x0290));
        assert_eq!(valid_base(0x0295, false), None);
        assert_eq!(valid_base(0x00F0, false), None);
        assert_eq!(valid_base(0xFFFF, true), None);
        assert_eq!(valid_base(0, true), None);
    }

    #[test]
    fn temperatures() {
        assert_eq!(byte_temp(45), Some(45.0));
        assert_eq!(byte_temp(0xF6), Some(-10.0));
        // Not connected: -128, 127, 0; out of range.
        assert_eq!(byte_temp(0x80), None);
        assert_eq!(byte_temp(0x7F), None);
        assert_eq!(byte_temp(0x00), None);
        assert_eq!(byte_temp(0xE0), None); // -32 °C
        assert_eq!(byte_temp(126), None);
        assert_eq!(half_temp(40, true), Some(40.5));
        assert_eq!(half_temp(0x80, true), None);
        assert_eq!(nct668x_temp(38, 0x80), Some(38.5));
        assert_eq!(nct668x_temp(0x7F, 0x00), None);
    }

    #[test]
    fn fans() {
        assert_eq!(ite_fan16(675), Some(1000));
        assert_eq!(ite_fan16(0), None);
        assert_eq!(ite_fan16(0xFFFF), None);
        assert_eq!(ite_fan16(0x3F), None);
        assert_eq!(ite_fan8(135, 2), Some(5000));
        assert_eq!(ite_fan8(0xFF, 2), None);
        assert_eq!(ite_fan8(0, 2), None);
        // 1350 = 0x546 → high 0x2A, low 0x06.
        assert_eq!(nct_fan13(0x2A, 0x06), Some(1000));
        assert_eq!(nct_fan13(0xFF, 0x1F), None);
        assert_eq!(nct_fan13(0, 0), None);
        assert_eq!(fan_rpm(0x04, 0xB0, 0), Some(1200));
        assert_eq!(fan_rpm(0, 0, 0), None);
        assert_eq!(fan_rpm(0xFF, 0xFF, 0), None);
        assert_eq!(fan_rpm(0, 100, 164), None);
        assert_eq!(fintek_fan(1500), Some(1000));
        assert_eq!(fintek_fan(0x0FFF), None);
        assert_eq!(fintek_fan(0), None);
        assert_eq!(winbond_fan(135, 1), Some(5000));
        assert_eq!(winbond_fan(0xFF, 1), None);
    }

    #[test]
    fn voltages() {
        assert_eq!(volt(0, 0.012, 1.0), None);
        assert_eq!(volt(0xFF, 0.012, 1.0), None);
        let v = volt(100, 0.012, 2.0).unwrap();
        assert!((v - 2.4).abs() < 1e-5);
        assert_eq!(ite_volt_meta(0, true, true), ("Vcore".to_string(), 1.0));
        assert_eq!(ite_volt_meta(7, true, true), ("3VSB".to_string(), 2.0));
        assert_eq!(ite_volt_meta(9, true, false), ("Voltage 10".to_string(), 1.0));
        assert_eq!(nct_volt_meta(8, false), ("VBAT".to_string(), 2.0));
        assert_eq!(nct_volt_meta(10, false), ("Voltage 11".to_string(), 1.0));
        assert_eq!(nct_volt_meta(10, true), ("Voltage 11".to_string(), 2.0));
        let v = nct668x_volt(0x40, 0x80, 0x64).unwrap();
        assert!((v - 2.064).abs() < 1e-4);
        assert_eq!(nct668x_volt(0, 0, 0x66), None);
    }

    #[test]
    fn labels() {
        assert_eq!(nct_temp_label(1), Some("SYSTIN"));
        assert_eq!(nct_temp_label(16), Some("PECI agent 0"));
        assert_eq!(nct_temp_label(0), None);
        assert_eq!(nct_temp_label(31), None);
        assert_eq!(nct668x_label(0x00), None);
        assert_eq!(nct668x_label(0x50), None);
        assert_eq!(nct668x_label(0x0B).as_deref(), Some("Thermistor 0"));
        assert_eq!(nct668x_label(0x08).as_deref(), Some("Thermistor 14"));
        assert_eq!(nct668x_label(0x21).as_deref(), Some("PECI 1.0"));
        assert_eq!(nct668x_label(0x42).as_deref(), Some("AMD TSI 90h"));
        assert_eq!(nct668x_label(0x48).as_deref(), Some("AMD TSI 9Ch"));
        assert_eq!(nct668x_label(0x49).as_deref(), Some("AMD TSI 9Dh"));
        assert_eq!(nct668x_label(0x6A).as_deref(), Some("VIN4"));
    }

    /// Manual check on real hardware (elevated, PawnIO installed):
    /// `cargo test --lib superio::tests::probe -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn probe() {
        println!("state: {:?}", state());
        println!("chip: {:?}", chip_name());
        let t = Instant::now();
        println!("{:#?}", read());
        println!("read took {:?}", t.elapsed());
    }
}
