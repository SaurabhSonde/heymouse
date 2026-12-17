//! The checks the "Looking for your mouse" screen lists: is anything
//! Logitech plugged in, and can this user open it.
//!
//! These read sysfs and `/dev/hidraw*` only to look. Nothing is written to
//! any device.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Checks {
    /// Receivers plugged in, by kind ("Bolt", "Unifying").
    pub receivers: Vec<String>,
    /// Logitech HID++ devices found, receivers included.
    pub found: usize,
    /// This user can read and write every one of them. `None` when there is
    /// nothing to check.
    pub permission: Option<bool>,
}

#[cfg(target_os = "linux")]
pub fn run() -> Checks {
    use hidpp::discovery::{scan, ReceiverKind};
    use rustix::fs::{access, Access};

    let Ok(nodes) = scan() else {
        return Checks::default();
    };
    let receivers = nodes
        .iter()
        .filter_map(|n| n.receiver)
        .map(|r| {
            match r {
                ReceiverKind::Bolt => "Bolt",
                ReceiverKind::Unifying => "Unifying",
                ReceiverKind::Nano => "Nano",
                ReceiverKind::Lightspeed => "Lightspeed",
            }
            .to_string()
        })
        .collect();
    let permission = (!nodes.is_empty()).then(|| {
        nodes
            .iter()
            .all(|n| access(&n.dev_path, Access::READ_OK | Access::WRITE_OK).is_ok())
    });
    Checks {
        receivers,
        found: nodes.len(),
        permission,
    }
}

#[cfg(not(target_os = "linux"))]
pub fn run() -> Checks {
    Checks::default()
}
