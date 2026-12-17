//! Reprogrammable controls v4 feature (`0x1B04`), read-only part.
//!
//! | Function | Name | Params | Reply |
//! | --- | --- | --- | --- |
//! | 0 | getCount | none | number of controls |
//! | 1 | getCidInfo | control index | CID, task ID, flags, position, group, group mask, extra flags |
//! | 2 | getCidReporting | CID | CID, reporting flags, remapped CID |
//!
//! Function 3 (setCidReporting) changes diversion and arrives with button
//! remapping (#5). Nothing in this file writes to the mouse.

use crate::device::Device;
use crate::error::Result;
use crate::feature_ids::REPROG_CONTROLS_V4;
use crate::transport::Transport;

/// Capability flags of a control, from `getCidInfo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ControlFlags {
    /// Byte 4 of the reply.
    pub flags: u8,
    /// Byte 8 of the reply (version 4 and newer).
    pub extra: u8,
}

impl ControlFlags {
    pub fn is_mouse_button(self) -> bool {
        self.flags & 0x01 != 0
    }
    pub fn reprogrammable(self) -> bool {
        self.flags & 0x10 != 0
    }
    /// Can be diverted to HID++ events, which is how HeyMouse remaps it.
    pub fn divertable(self) -> bool {
        self.flags & 0x20 != 0
    }
    /// Could be diverted persistently. HeyMouse never uses this.
    pub fn persistently_divertable(self) -> bool {
        self.flags & 0x40 != 0
    }
    pub fn virtual_control(self) -> bool {
        self.flags & 0x80 != 0
    }
    /// Can report raw movement while held: needed for gestures.
    pub fn raw_xy(self) -> bool {
        self.extra & 0x01 != 0
    }
}

/// One control (button) as the mouse describes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlInfo {
    /// Control ID: stable across Logitech devices for the same button kind.
    pub cid: u16,
    /// Task ID: what the button does by default.
    pub task_id: u16,
    pub flags: ControlFlags,
    pub position: u8,
    pub group: u8,
    pub group_mask: u8,
}

impl ControlInfo {
    /// Parses a `getCidInfo` reply.
    pub fn parse(p: &[u8]) -> ControlInfo {
        ControlInfo {
            cid: u16::from_be_bytes([p[0], p[1]]),
            task_id: u16::from_be_bytes([p[2], p[3]]),
            flags: ControlFlags {
                flags: p[4],
                extra: p[8],
            },
            position: p[5],
            group: p[6],
            group_mask: p[7],
        }
    }
}

/// Current reporting state of a control, from `getCidReporting`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Reporting {
    pub cid: u16,
    pub flags: u8,
    /// Control the button is remapped to, or its own CID / 0 if not.
    pub remap: u16,
}

impl Reporting {
    pub fn parse(p: &[u8]) -> Reporting {
        Reporting {
            cid: u16::from_be_bytes([p[0], p[1]]),
            flags: p[2],
            remap: u16::from_be_bytes([p[3], p[4]]),
        }
    }
    /// Currently diverted to HID++ events.
    pub fn diverted(self) -> bool {
        self.flags & 0x01 != 0
    }
    /// Diverted persistently (set by another tool; HeyMouse never sets it).
    pub fn persistently_diverted(self) -> bool {
        self.flags & 0x04 != 0
    }
    /// Raw XY reporting is on.
    pub fn raw_xy(self) -> bool {
        self.flags & 0x10 != 0
    }
}

/// A readable name for well-known control IDs.
pub fn control_name(cid: u16) -> Option<&'static str> {
    Some(match cid {
        0x0050 => "Left click",
        0x0051 => "Right click",
        0x0052 => "Middle click",
        0x0053 => "Back",
        0x0056 => "Forward",
        0x00C3 => "Gesture button",
        0x00C4 => "SmartShift (wheel mode)",
        0x00D7 => "Virtual gesture button",
        0x01A0 => "Haptic sense button (unconfirmed)",
        _ => return None,
    })
}

impl<T: Transport> Device<T> {
    /// Lists every control with its capabilities. Read only.
    pub fn controls(&mut self) -> Result<Vec<ControlInfo>> {
        let count = self.call(REPROG_CONTROLS_V4, 0x0, &[])?.params()[0];
        let mut out = Vec::with_capacity(usize::from(count));
        for i in 0..count {
            let reply = self.call(REPROG_CONTROLS_V4, 0x1, &[i])?;
            out.push(ControlInfo::parse(reply.params()));
        }
        Ok(out)
    }

    /// Reads how a control reports right now. Read only.
    pub fn control_reporting(&mut self, cid: u16) -> Result<Reporting> {
        let [hi, lo] = cid.to_be_bytes();
        Ok(Reporting::parse(
            self.call(REPROG_CONTROLS_V4, 0x2, &[hi, lo])?.params(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::MockTransport;

    #[test]
    fn parses_gesture_button() {
        // CID 0x00C3, TID 0x00DD, reprogrammable + divertable + persist,
        // position 0, group 3, mask 0, raw XY.
        let c = ControlInfo::parse(&[0x00, 0xC3, 0x00, 0xDD, 0x70, 0x00, 0x03, 0x00, 0x01]);
        assert_eq!(c.cid, 0x00C3);
        assert_eq!(c.task_id, 0x00DD);
        assert!(c.flags.reprogrammable());
        assert!(c.flags.divertable());
        assert!(c.flags.persistently_divertable());
        assert!(c.flags.raw_xy());
        assert!(!c.flags.is_mouse_button());
        assert_eq!(control_name(c.cid), Some("Gesture button"));
    }

    #[test]
    fn parses_reporting() {
        let r = Reporting::parse(&[0x00, 0xC3, 0x11, 0x00, 0x00]);
        assert!(r.diverted());
        assert!(r.raw_xy());
        assert!(!r.persistently_diverted());
    }

    #[test]
    fn lists_controls_read_only() {
        let mut mock = MockTransport::new()
            .expect(
                &[0x10, 0xFF, 0x00, 0x01, 0x1B, 0x04],
                &[&[0x11, 0xFF, 0x00, 0x01, 0x08, 0x00, 0x05]],
            )
            .expect(&[0x10, 0xFF, 0x08, 0x02], &[&[0x11, 0xFF, 0x08, 0x02, 2]])
            .expect(
                &[0x10, 0xFF, 0x08, 0x13, 0x00],
                &[&[
                    0x11, 0xFF, 0x08, 0x13, 0x00, 0x50, 0x00, 0x38, 0x01, 0x01, 0x01, 0x00, 0x00,
                ]],
            )
            .expect(
                &[0x10, 0xFF, 0x08, 0x14, 0x01],
                &[&[
                    0x11, 0xFF, 0x08, 0x14, 0x00, 0xC3, 0x00, 0xDD, 0x30, 0x00, 0x03, 0x00, 0x01,
                ]],
            )
            .expect(
                &[0x10, 0xFF, 0x08, 0x25, 0x00, 0xC3],
                &[&[0x11, 0xFF, 0x08, 0x25, 0x00, 0xC3, 0x00, 0x00, 0x00]],
            );
        let mut dev = Device::new(&mut mock, 0xFF);
        let controls = dev.controls().unwrap();
        assert_eq!(controls.len(), 2);
        assert_eq!(controls[0].cid, 0x0050);
        assert!(controls[0].flags.is_mouse_button());
        assert!(!controls[0].flags.divertable());
        let r = dev.control_reporting(0x00C3).unwrap();
        assert!(!r.diverted());
        drop(dev);
        assert!(mock.is_done());
        // Only functions 0, 1 and 2 were used: no setCidReporting (3).
        for w in mock.written() {
            if w[2] == 0x08 {
                assert!(w[3] >> 4 <= 2, "write {w:02x?}");
            }
        }
    }
}
