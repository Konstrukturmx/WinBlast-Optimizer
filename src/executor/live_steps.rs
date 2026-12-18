//! Runs the live steps of [`crate::executor::live_effect`] on this PC.
//!
//! `SystemParametersInfoW` is called without `SPIF_UPDATEINIFILE`: the registry already holds the
//! value (recorded in the ledger) and must not be written a second time.

use core::ffi::c_void;

use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, ANIMATIONINFO, SPI_GETFILTERKEYS, SPI_SETANIMATION, SPI_SETFILTERKEYS,
    SPI_SETHUNGAPPTIMEOUT, SPI_SETMENUSHOWDELAY, SPI_SETMOUSE, SPI_SETMOUSEHOVERTIME,
    SPI_SETSTICKYKEYS, SPI_SETTOGGLEKEYS, SPI_SETWAITTOKILLTIMEOUT,
    SYSTEM_PARAMETERS_INFO_ACTION as Action, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS as Flags,
};

use crate::core::error::{Result, WinBlastError};
use crate::executor::live_effect::{ui_effect_action, LiveStep};
use crate::executor::svc_mutator;

/// `STICKYKEYS` and `TOGGLEKEYS` have the same layout.
#[repr(C)]
struct KeyFlags {
    size: u32,
    flags: u32,
}

#[repr(C)]
struct FilterKeys {
    size: u32,
    flags: u32,
    times: [u32; 4],
}

fn spi(action: Action, ui: u32, pv: *mut c_void) -> Result<()> {
    // SAFETY: every caller passes the parameter type that the documentation names for `action`.
    unsafe { SystemParametersInfoW(action, ui, Some(pv), Flags(0)) }
        .map_err(|e| WinBlastError::TweakFailed(format!("SystemParametersInfo {:#x}: {e}", action.0)))
}

fn key_flags(action: Action, flags: u32) -> Result<()> {
    let size = size_of::<KeyFlags>() as u32;
    let mut k = KeyFlags { size, flags };
    spi(action, size, (&raw mut k).cast())
}

pub fn run(step: &LiveStep) -> Result<()> {
    let none = std::ptr::null_mut();
    match step {
        LiveStep::Mouse(values) => {
            let mut v = *values;
            spi(SPI_SETMOUSE, 0, v.as_mut_ptr().cast())
        }
        LiveStep::MouseHoverTime(ms) => spi(SPI_SETMOUSEHOVERTIME, *ms, none),
        LiveStep::MenuShowDelay(ms) => spi(SPI_SETMENUSHOWDELAY, *ms, none),
        LiveStep::WaitToKillTimeout(ms) => spi(SPI_SETWAITTOKILLTIMEOUT, *ms, none),
        LiveStep::HungAppTimeout(ms) => spi(SPI_SETHUNGAPPTIMEOUT, *ms, none),
        LiveStep::MinimizeAnimation(on) => {
            let size = size_of::<ANIMATIONINFO>() as u32;
            let mut a = ANIMATIONINFO { cbSize: size, iMinAnimate: i32::from(*on) };
            spi(SPI_SETANIMATION, size, (&raw mut a).cast())
        }
        // These take the BOOL itself in the pointer argument.
        LiveStep::UiEffect { bit, on } => {
            spi(Action(ui_effect_action(*bit)), 0, usize::from(*on) as *mut c_void)
        }
        LiveStep::StickyKeys(flags) => key_flags(SPI_SETSTICKYKEYS, *flags),
        LiveStep::ToggleKeys(flags) => key_flags(SPI_SETTOGGLEKEYS, *flags),
        LiveStep::FilterKeys(flags) => {
            let size = size_of::<FilterKeys>() as u32;
            let mut k = FilterKeys { size, flags: 0, times: [0; 4] };
            spi(SPI_GETFILTERKEYS, size, (&raw mut k).cast())?;
            k.flags = *flags;
            spi(SPI_SETFILTERKEYS, size, (&raw mut k).cast())
        }
        LiveStep::Ipv4 { key, value } => {
            let out = crate::core::process::SilentCommand::new("netsh")
                .args(["interface", "ipv4", "set", "global", &format!("{key}={value}"), "store=active"])
                .output()
                .map_err(|e| WinBlastError::TweakFailed(format!("netsh {key}: {e}")))?;
            if out.status.success() {
                Ok(())
            } else {
                Err(WinBlastError::TweakFailed(format!("netsh {key}={value} failed")))
            }
        }
        LiveStep::ServiceStart { name, start_type } => {
            svc_mutator::set_service_start_type(name, *start_type)
        }
        LiveStep::ServiceReload(name) => svc_mutator::reload_service(name),
    }
}
