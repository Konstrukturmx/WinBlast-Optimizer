//! Hardware detection subsystem.
//!
//! Detects CPU topology, GPU capabilities, and captures latency snapshots.

pub mod bios;
pub mod cpu_temp;
pub mod cpu;
pub mod d3dkmt;
pub mod disks;
pub mod driver_update;
pub mod fans;
pub mod gpu;
pub mod latency;
pub mod lazy_loader;
pub mod monitor;
pub mod net_latency;
pub mod nvml;
pub mod parking;
pub mod pdh;
pub mod power;
pub mod power_governor;
pub mod storage;
pub mod tbw;
pub mod sys_inventory;
pub mod thermal;
pub mod thermal_modes;
pub mod wmi_lite;
