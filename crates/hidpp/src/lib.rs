//! Logitech HID++ 2.0 protocol for HeyMouse.
//!
//! This crate speaks the protocol through a [`Transport`], so every part of
//! it can be tested without a mouse attached. On Linux, [`hidraw::Hidraw`]
//! is the real transport and [`discovery`] finds the nodes.
//!
//! Safety rule for the whole project: we only send requests that the HID++
//! protocol defines for reading state or changing volatile settings. We never
//! write firmware, never touch the DFU features and never set persistent
//! flags. [`Device::call`] refuses every feature in
//! [`feature_ids::FORBIDDEN`] before anything is written.

pub mod device;
pub mod discovery;
pub mod error;
pub mod feature_ids;
pub mod features;
#[cfg(target_os = "linux")]
pub mod hidraw;
pub mod probe;
pub mod report;
pub mod transport;

pub use device::{Device, FeatureFlags, FeatureInfo};
pub use error::{Error, Result};
pub use features::battery::{Battery, BatteryLevel, Charging};
pub use features::device_name::DeviceKind;
pub use features::root::ProtocolVersion;
pub use report::{Report, ReportKind};
pub use transport::{MockTransport, Transport};

/// Logitech's USB vendor ID.
pub const LOGITECH_VENDOR_ID: u16 = 0x046d;
