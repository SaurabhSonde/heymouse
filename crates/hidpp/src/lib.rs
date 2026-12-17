//! Logitech HID++ 2.0 protocol for HeyMouse.
//!
//! This crate only speaks the protocol. It never opens devices by itself:
//! callers hand it a [`Transport`], so every part of it can be tested without
//! a mouse attached.
//!
//! Safety rule for the whole project: we only send requests that the HID++
//! protocol defines for reading state or changing volatile settings. We never
//! write firmware, never touch the DFU features and never set persistent
//! flags. [`Device::call`] refuses every feature in
//! [`feature_ids::FORBIDDEN`] before anything is written.

pub mod device;
pub mod error;
pub mod feature_ids;
pub mod features;
pub mod report;
pub mod transport;

pub use device::{Device, FeatureFlags, FeatureInfo};
pub use error::{Error, Result};
pub use features::root::ProtocolVersion;
pub use report::{Report, ReportKind};
pub use transport::{MockTransport, Transport};

/// Logitech's USB vendor ID.
pub const LOGITECH_VENDOR_ID: u16 = 0x046d;
