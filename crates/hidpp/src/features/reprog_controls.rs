//! Reprogrammable controls v4 feature (`0x1B04`), read-only part.
//!
//! | Function | Name | Params | Reply |
//! | --- | --- | --- | --- |
//! | 0 | getCount | none | number of controls |
//! | 1 | getCidInfo | control index | CID, task ID, flags, position, group, group mask, extra flags |
//! | 2 | getCidReporting | CID | CID, reporting flags, remapped CID |
//! | 3 | setCidReporting | CID, flags, remap CID | echo |
//!
//! The mouse sends two events (software ID 0) for diverted controls:
//!
//! | Function | Event | Params |
//! | --- | --- | --- |
//! | 0 | divertedButtonsEvent | up to four CIDs held right now (0 = none) |
//! | 1 | divertedRawMouseXYEvent | dx, dy as signed 16-bit, big endian |
//!
//! HeyMouse only uses *temporary* diversion. The mouse forgets it when it
//! sleeps, switches host or loses power, which is why the service re-applies
//! it on every reconnect. The persistent bits (`0x04` / `0x08`) are never set,
//! and [`set_divert`](Device::set_divert) has no way to set them.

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

/// Reporting flag bits for `setCidReporting`. Each setting has a "valid"
/// bit that says whether to change it.
mod flag {
    pub const DIVERT: u8 = 0x01;
    pub const DIVERT_VALID: u8 = 0x02;
    pub const RAW_XY: u8 = 0x10;
    pub const RAW_XY_VALID: u8 = 0x20;
    /// Persistent diversion: never sent by HeyMouse.
    pub const PERSIST_BITS: u8 = 0x04 | 0x08;
}

/// Builds the flags byte for `setCidReporting`. Only temporary diversion and
/// raw XY can be expressed, so the persistent bits are always zero.
pub fn divert_flags(divert: bool, raw_xy: bool) -> u8 {
    let mut f = flag::DIVERT_VALID | flag::RAW_XY_VALID;
    if divert {
        f |= flag::DIVERT;
    }
    if divert && raw_xy {
        f |= flag::RAW_XY;
    }
    debug_assert_eq!(f & flag::PERSIST_BITS, 0);
    f
}

/// An event the mouse sends for diverted controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlEvent {
    /// The set of diverted controls held right now, up to four. Unused
    /// slots are zero. An all-zero set means everything was released.
    Held([u16; 4]),
    /// Raw movement while a raw-XY control is held.
    RawXy { dx: i16, dy: i16 },
}

impl ControlEvent {
    /// Parses an event report, given the feature index of `0x1B04` on this
    /// device. Returns `None` for anything else, including replies (which
    /// carry a non-zero software ID).
    pub fn parse(report: &crate::report::Report, feature_index: u8) -> Option<ControlEvent> {
        if report.feature_index() != feature_index || report.sw_id() != 0 {
            return None;
        }
        let p = report.params();
        match report.function() {
            0 => Some(ControlEvent::Held([
                u16::from_be_bytes([p[0], p[1]]),
                u16::from_be_bytes([p[2], p[3]]),
                u16::from_be_bytes([p[4], p[5]]),
                u16::from_be_bytes([p[6], p[7]]),
            ])),
            1 => Some(ControlEvent::RawXy {
                dx: i16::from_be_bytes([p[0], p[1]]),
                dy: i16::from_be_bytes([p[2], p[3]]),
            }),
            _ => None,
        }
    }
}

/// A press or release of one diverted control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonEdge {
    Pressed(u16),
    Released(u16),
}

/// Turns the "held right now" snapshots from the mouse into press and
/// release edges.
#[derive(Debug, Clone, Default)]
pub struct HeldTracker {
    held: Vec<u16>,
}

impl HeldTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Controls held according to the last snapshot.
    pub fn held(&self) -> &[u16] {
        &self.held
    }

    /// Feeds one snapshot and returns what changed: releases first, then
    /// presses, each in the order the mouse listed them.
    pub fn update(&mut self, snapshot: [u16; 4]) -> Vec<ButtonEdge> {
        let now: Vec<u16> = snapshot.iter().copied().filter(|&c| c != 0).collect();
        let mut edges = Vec::new();
        for &c in &self.held {
            if !now.contains(&c) {
                edges.push(ButtonEdge::Released(c));
            }
        }
        for &c in &now {
            if !self.held.contains(&c) {
                edges.push(ButtonEdge::Pressed(c));
            }
        }
        self.held = now;
        edges
    }

    /// Releases everything, for example when the mouse disconnects while a
    /// button is held, so nothing stays stuck down.
    pub fn release_all(&mut self) -> Vec<ButtonEdge> {
        self.held.drain(..).map(ButtonEdge::Released).collect()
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

    /// Temporarily diverts a control to HID++ events (`divert = true`) or
    /// gives it back to normal clicks (`divert = false`). With `raw_xy`, the
    /// mouse also sends movement while the control is held, for gestures.
    ///
    /// Refuses controls the mouse says are not divertable, without sending
    /// anything. Never sets persistent diversion.
    pub fn set_divert(&mut self, control: &ControlInfo, divert: bool, raw_xy: bool) -> Result<()> {
        if !control.flags.divertable() {
            return Err(crate::error::Error::NotDivertable(control.cid));
        }
        let raw_xy = raw_xy && control.flags.raw_xy();
        let [hi, lo] = control.cid.to_be_bytes();
        // Remap CID 0 means "leave the remap as it is".
        self.call(
            REPROG_CONTROLS_V4,
            0x3,
            &[hi, lo, divert_flags(divert, raw_xy), 0, 0],
        )?;
        Ok(())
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
    fn divert_flags_never_persist() {
        for divert in [false, true] {
            for raw in [false, true] {
                assert_eq!(divert_flags(divert, raw) & 0x0C, 0);
            }
        }
        assert_eq!(divert_flags(true, false), 0x23);
        assert_eq!(divert_flags(true, true), 0x33);
        // Undivert also switches raw XY off.
        assert_eq!(divert_flags(false, true), 0x22);
    }

    #[test]
    fn set_divert_sends_temporary_divert() {
        let gesture = ControlInfo::parse(&[0x00, 0xC3, 0x00, 0xDD, 0x30, 0x00, 0x03, 0x00, 0x01]);
        let mut mock = MockTransport::new()
            .expect(
                &[0x10, 0x02, 0x00, 0x01, 0x1B, 0x04],
                &[&[0x11, 0x02, 0x00, 0x01, 0x08, 0x00, 0x05]],
            )
            .expect(
                &[0x11, 0x02, 0x08, 0x32, 0x00, 0xC3, 0x33, 0x00, 0x00],
                &[&[0x11, 0x02, 0x08, 0x32, 0x00, 0xC3, 0x33, 0x00, 0x00]],
            )
            .expect(
                &[0x11, 0x02, 0x08, 0x33, 0x00, 0xC3, 0x22, 0x00, 0x00],
                &[&[0x11, 0x02, 0x08, 0x33, 0x00, 0xC3, 0x22, 0x00, 0x00]],
            );
        let mut dev = Device::new(&mut mock, 2);
        dev.set_divert(&gesture, true, true).unwrap();
        dev.set_divert(&gesture, false, true).unwrap();
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn set_divert_refuses_fixed_buttons() {
        let left = ControlInfo::parse(&[0x00, 0x50, 0x00, 0x38, 0x01, 0x01, 0x01, 0x00, 0x00]);
        let mut mock = MockTransport::new();
        let mut dev = Device::new(&mut mock, 2);
        assert!(matches!(
            dev.set_divert(&left, true, false),
            Err(crate::error::Error::NotDivertable(0x0050))
        ));
        drop(dev);
        assert!(mock.written().is_empty());
    }

    #[test]
    fn parses_events() {
        use crate::report::Report;
        let held = Report::parse(&[
            0x11, 0x02, 0x08, 0x00, 0x00, 0xC3, 0x00, 0x56, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ])
        .unwrap();
        assert_eq!(
            ControlEvent::parse(&held, 0x08),
            Some(ControlEvent::Held([0x00C3, 0x0056, 0, 0]))
        );
        let xy = Report::parse(&[
            0x11, 0x02, 0x08, 0x10, 0xFF, 0xF6, 0x00, 0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ])
        .unwrap();
        assert_eq!(
            ControlEvent::parse(&xy, 0x08),
            Some(ControlEvent::RawXy { dx: -10, dy: 5 })
        );
        // Wrong feature index or a reply (sw_id != 0): not an event.
        assert_eq!(ControlEvent::parse(&xy, 0x07), None);
        let reply = Report::parse(&[
            0x11, 0x02, 0x08, 0x13, 0x00, 0xC3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ])
        .unwrap();
        assert_eq!(ControlEvent::parse(&reply, 0x08), None);
    }

    #[test]
    fn tracker_turns_snapshots_into_edges() {
        let mut t = HeldTracker::new();
        assert_eq!(t.update([0xC3, 0, 0, 0]), vec![ButtonEdge::Pressed(0xC3)]);
        assert_eq!(
            t.update([0xC3, 0x56, 0, 0]),
            vec![ButtonEdge::Pressed(0x56)]
        );
        assert_eq!(t.update([0x56, 0, 0, 0]), vec![ButtonEdge::Released(0xC3)]);
        assert_eq!(t.update([0x56, 0, 0, 0]), vec![]);
        assert_eq!(t.release_all(), vec![ButtonEdge::Released(0x56)]);
        assert!(t.held().is_empty());
        assert_eq!(t.update([0, 0, 0, 0]), vec![]);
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
