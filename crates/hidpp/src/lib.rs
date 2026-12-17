//! Logitech HID++ 2.0 protocol for HeyMouse.
//!
//! This crate only speaks the protocol. It never opens devices by itself:
//! callers hand it a transport, so every part of it can be tested without a
//! mouse attached.
//!
//! Safety rule for the whole project: we only send requests that the HID++
//! protocol defines for reading state or changing volatile settings. We never
//! write firmware, never touch the DFU features and never set persistent flags.

/// Logitech's USB vendor ID.
pub const LOGITECH_VENDOR_ID: u16 = 0x046d;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendor_id_is_logitech() {
        assert_eq!(LOGITECH_VENDOR_ID, 0x046d);
    }
}
