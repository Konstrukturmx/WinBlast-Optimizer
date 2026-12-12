//! Hardware detection subsystem.
//!
//! Detects CPU topology, GPU capabilities, and captures latency snapshots.

pub mod bios;
pub mod calibrate;
pub mod cpu_temp;
pub mod cpu;
pub mod d3dkmt;
pub mod disks;
pub mod driver_update;
pub mod fans;
pub mod gpu;
pub mod gpu_sensors;
pub mod laptop_fans;
pub mod latency;
pub mod monitor;
pub mod net_latency;
pub mod nvml;
pub mod parking;
pub mod pawnio;
pub mod pawnio_setup;
pub mod pdh;
pub mod power;
pub mod profile;
pub mod storage;
pub mod superio;
pub mod tbw;
pub mod sensor_engine;
pub mod sys_inventory;
pub mod thermal;
pub mod thermal_modes;
pub mod wmi_lite;
