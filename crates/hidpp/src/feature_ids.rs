//! HID++ 2.0 feature IDs.
//!
//! These match the IDs used by Solaar and OpenLogi. Confirm each one against
//! a feature dump (`heymouse-cli dump`) from a real mouse before relying on
//! it, especially the haptics feature, which is reverse engineered.

pub const ROOT: u16 = 0x0000;
pub const FEATURE_SET: u16 = 0x0001;
pub const FEATURE_INFO: u16 = 0x0002;
pub const DEVICE_FW_VERSION: u16 = 0x0003;
pub const DEVICE_UNIT_ID: u16 = 0x0004;
pub const DEVICE_NAME: u16 = 0x0005;
pub const DEVICE_GROUPS: u16 = 0x0006;
pub const DEVICE_FRIENDLY_NAME: u16 = 0x0007;
pub const KEEP_ALIVE: u16 = 0x0008;
pub const CONFIG_CHANGE: u16 = 0x0020;
pub const CRYPTO_ID: u16 = 0x0021;
pub const BATTERY_STATUS: u16 = 0x1000;
pub const BATTERY_VOLTAGE: u16 = 0x1001;
pub const UNIFIED_BATTERY: u16 = 0x1004;
pub const CHANGE_HOST: u16 = 0x1814;
pub const HOSTS_INFO: u16 = 0x1815;
pub const HAPTIC: u16 = 0x19B0;
pub const REPROG_CONTROLS_V4: u16 = 0x1B04;
pub const WIRELESS_DEVICE_STATUS: u16 = 0x1D4B;
pub const SMART_SHIFT: u16 = 0x2110;
pub const SMART_SHIFT_ENHANCED: u16 = 0x2111;
pub const HIRES_WHEEL: u16 = 0x2121;
pub const THUMB_WHEEL: u16 = 0x2150;
pub const ADJUSTABLE_DPI: u16 = 0x2201;
pub const EXTENDED_ADJUSTABLE_DPI: u16 = 0x2202;

/// Features HeyMouse must never call: firmware update, manufacturing and
/// test modes, factory reset and hidden engineering features. The device
/// layer refuses any request to these, whatever the caller asks.
pub const FORBIDDEN: &[u16] = &[
    0x00C0, // DFU control (legacy)
    0x00C1, // DFU control (unsigned)
    0x00C2, // DFU control (signed)
    0x00C3, // DFU control (secure)
    0x00D0, // DFU
    0x1800, // generic test
    0x1801, // manufacturing mode
    0x1802, // device reset
    0x1803, // GPIO access
    0x1805, // OOB state
    0x1806, // configurable device properties
    0x1E00, // enable hidden features
    0x1E01, // manage deactivatable features
    0x1E02, // manage deactivatable features (auth)
    0x1EB0, // TDE memory access
    0x1F1F, // firmware properties
];

/// True if HeyMouse refuses to talk to this feature.
pub fn is_forbidden(id: u16) -> bool {
    FORBIDDEN.contains(&id)
}

/// A readable name for a feature ID, for logs and the feature dump.
pub fn name(id: u16) -> Option<&'static str> {
    Some(match id {
        ROOT => "Root",
        FEATURE_SET => "Feature set",
        FEATURE_INFO => "Feature info",
        DEVICE_FW_VERSION => "Firmware version",
        DEVICE_UNIT_ID => "Unit ID",
        DEVICE_NAME => "Device name and type",
        DEVICE_GROUPS => "Device groups",
        DEVICE_FRIENDLY_NAME => "Friendly name",
        KEEP_ALIVE => "Keep alive",
        CONFIG_CHANGE => "Config change",
        CRYPTO_ID => "Crypto ID",
        BATTERY_STATUS => "Battery status",
        BATTERY_VOLTAGE => "Battery voltage",
        UNIFIED_BATTERY => "Unified battery",
        CHANGE_HOST => "Change host (Easy-Switch)",
        HOSTS_INFO => "Hosts info",
        HAPTIC => "Haptics",
        REPROG_CONTROLS_V4 => "Reprogrammable controls v4",
        WIRELESS_DEVICE_STATUS => "Wireless device status",
        SMART_SHIFT => "SmartShift",
        SMART_SHIFT_ENHANCED => "SmartShift (enhanced)",
        HIRES_WHEEL => "High-resolution wheel",
        THUMB_WHEEL => "Thumb wheel",
        ADJUSTABLE_DPI => "Adjustable DPI",
        EXTENDED_ADJUSTABLE_DPI => "Extended adjustable DPI",
        0x00C0..=0x00C3 | 0x00D0 => "Firmware update (never used)",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firmware_update_is_forbidden() {
        for id in [0x00C2, 0x00C3, 0x00D0, 0x1802] {
            assert!(is_forbidden(id), "{id:#06x}");
        }
        for id in [
            ROOT,
            FEATURE_SET,
            REPROG_CONTROLS_V4,
            ADJUSTABLE_DPI,
            HAPTIC,
        ] {
            assert!(!is_forbidden(id), "{id:#06x}");
        }
    }

    #[test]
    fn names() {
        assert_eq!(name(0x1B04), Some("Reprogrammable controls v4"));
        assert_eq!(name(0x00D0), Some("Firmware update (never used)"));
        assert_eq!(name(0x7777), None);
    }
}
