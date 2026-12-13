//! Read-only Linux hardware and bound-driver discovery.

pub mod detector;
pub mod models;

pub use detector::detect_hardware;
pub use models::{HardwareDevice, HardwareKind};
