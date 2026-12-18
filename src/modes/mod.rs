//! Thermal and fan modes, the heat guard and Calibrate: actions that change the system and record
//! every change in the undo ledger. They sit above `hardware` (which only reads and sets hardware)
//! and use the engine for the ledger and the mutation lock.

pub mod calibrate;
pub mod thermal_modes;
