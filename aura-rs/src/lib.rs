//! Shared core for the aura CLI, the daemon and the GUI: HID transport,
//! controller model, wire protocol, effect engine and the UI itself.

pub mod audio;
pub mod cli;
pub mod config;
pub mod device;
pub mod ffi;
pub mod fx;
pub mod gui;
pub mod hid;
pub mod music;
pub mod proto;
