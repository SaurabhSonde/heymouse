//! Thumb wheel (`0x2150`): the side wheel on MX Master mice.
//!
//! | Function | Name | Params | Reply |
//! | --- | --- | --- | --- |
//! | 0 | getThumbwheelInfo | | native res (BE), diverted res (BE), default direction, capabilities, time unit (BE) |
//! | 1 | getThumbwheelStatus | | reporting mode, flags |
//! | 2 | setThumbwheelReporting | reporting mode, invert | |
//!
//! Reporting mode 0 is native (the wheel scrolls sideways as usual) and 1 is
//! diverted (its movement comes to HeyMouse as events, to drive actions
//! like zoom or volume). Status flags: bit 0 inverted.
//!
//! The event (function 0, software id 0) while diverted:
//! rotation (i16 BE), time elapsed (u16 BE), rotation status (0 none,
//! 1 start, 2 active, 3 stop), flags (bit 1 touch, bit 2 proximity,
//! bit 3 single tap).

use crate::device::Device;
use crate::error::{Error, Result};
use crate::feature_ids::THUMB_WHEEL;
use crate::report::Report;
use crate::transport::Transport;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbWheelInfo {
    /// Steps per full turn when scrolling normally.
    pub native_resolution: u16,
    /// Steps per full turn when diverted to HeyMouse.
    pub diverted_resolution: u16,
    /// Whether positive rotation means right or forward (true) or left or
    /// back (false), before any inversion.
    pub positive_is_right: bool,
    pub has_touch: bool,
    pub has_proximity: bool,
    pub has_single_tap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbWheelStatus {
    pub diverted: bool,
    pub inverted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationPhase {
    Idle,
    Start,
    Active,
    Stop,
}

/// One thumb wheel event while the wheel is diverted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbWheelEvent {
    pub rotation: i16,
    pub phase: RotationPhase,
    pub touched: bool,
    pub tapped: bool,
}

impl ThumbWheelEvent {
    /// Reads a thumb wheel event, if `report` is one from the thumb wheel at
    /// `feature_index`.
    pub fn parse(report: &Report, feature_index: u8) -> Option<ThumbWheelEvent> {
        if report.feature_index() != feature_index || report.sw_id() != 0 || report.function() != 0
        {
            return None;
        }
        let p = report.params();
        if p.len() < 6 {
            return None;
        }
        let phase = match p[4] {
            0 => RotationPhase::Idle,
            1 => RotationPhase::Start,
            2 => RotationPhase::Active,
            3 => RotationPhase::Stop,
            _ => return None,
        };
        Some(ThumbWheelEvent {
            rotation: i16::from_be_bytes([p[0], p[1]]),
            phase,
            touched: p[5] & (1 << 1) != 0,
            tapped: p[5] & (1 << 3) != 0,
        })
    }
}

impl<T: Transport> Device<T> {
    /// What the thumb wheel can do. Read only.
    pub fn thumb_wheel_info(&mut self) -> Result<ThumbWheelInfo> {
        let reply = self.call(THUMB_WHEEL, 0, &[])?;
        let p = reply.params();
        if p.len() < 6 {
            return Err(Error::UnexpectedReply("short thumb wheel info"));
        }
        Ok(ThumbWheelInfo {
            native_resolution: u16::from_be_bytes([p[0], p[1]]),
            diverted_resolution: u16::from_be_bytes([p[2], p[3]]),
            positive_is_right: p[4] & 0x01 != 0,
            has_touch: p[5] & (1 << 1) != 0,
            has_proximity: p[5] & (1 << 2) != 0,
            has_single_tap: p[5] & (1 << 3) != 0,
        })
    }

    /// The thumb wheel's mode now. Read only.
    pub fn thumb_wheel_status(&mut self) -> Result<ThumbWheelStatus> {
        let reply = self.call(THUMB_WHEEL, 1, &[])?;
        let p = reply.params();
        Ok(ThumbWheelStatus {
            diverted: p[0] == 1,
            inverted: p[1] & 0x01 != 0,
        })
    }

    /// Sets whether the thumb wheel scrolls normally or sends its movement
    /// to HeyMouse, and its direction. Both are set in one message, so pass
    /// the current value of the one you aren't changing.
    pub fn set_thumb_wheel(&mut self, diverted: bool, inverted: bool) -> Result<()> {
        self.call(THUMB_WHEEL, 2, &[u8::from(diverted), u8::from(inverted), 0])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::MockTransport;

    #[test]
    fn reads_info_status_and_sets() {
        let mut mock = MockTransport::new()
            .expect(
                &[0x10, 0xFF, 0x00, 0x01, 0x21, 0x50],
                &[&[0x11, 0xFF, 0x00, 0x01, 0x0E, 0x00, 0x00]],
            )
            .expect(
                &[0x10, 0xFF, 0x0E, 0x02],
                &[&[
                    0x11, 0xFF, 0x0E, 0x02, 0x00, 0x12, 0x00, 0xF0, 0x01, 0x0E, 0x00, 0x00,
                ]],
            )
            .expect(
                &[0x10, 0xFF, 0x0E, 0x13],
                &[&[0x11, 0xFF, 0x0E, 0x13, 0x00, 0x01]],
            )
            .expect(
                &[0x10, 0xFF, 0x0E, 0x24, 0x01, 0x01, 0x00],
                &[&[0x11, 0xFF, 0x0E, 0x24]],
            );
        let mut dev = Device::new(&mut mock, 0xFF);
        let info = dev.thumb_wheel_info().unwrap();
        assert_eq!(info.native_resolution, 18);
        assert_eq!(info.diverted_resolution, 240);
        assert!(info.positive_is_right);
        assert!(info.has_touch && info.has_proximity && info.has_single_tap);
        let st = dev.thumb_wheel_status().unwrap();
        assert_eq!(
            st,
            ThumbWheelStatus {
                diverted: false,
                inverted: true
            }
        );
        dev.set_thumb_wheel(true, st.inverted).unwrap();
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn parses_events() {
        let r = Report::parse(&[
            0x11, 0xFF, 0x0E, 0x00, 0xFF, 0xFB, 0x00, 0x10, 0x02, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0,
        ])
        .unwrap();
        assert_eq!(
            ThumbWheelEvent::parse(&r, 0x0E),
            Some(ThumbWheelEvent {
                rotation: -5,
                phase: RotationPhase::Active,
                touched: true,
                tapped: false
            })
        );
        // Wrong feature, or a reply to our own request: not an event.
        assert_eq!(ThumbWheelEvent::parse(&r, 0x0F), None);
        let reply = Report::parse(&[
            0x11, 0xFF, 0x0E, 0x01, 0, 1, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ])
        .unwrap();
        assert_eq!(ThumbWheelEvent::parse(&reply, 0x0E), None);
    }
}
