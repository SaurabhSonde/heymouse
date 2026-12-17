//! High-resolution wheel (`0x2121`): the main scroll wheel's direction.
//!
//! | Function | Name | Params | Reply |
//! | --- | --- | --- | --- |
//! | 0 | getWheelCapability | | multiplier, flags, ratchets per turn, diameter |
//! | 1 | getWheelMode | | mode |
//! | 2 | setWheelMode | mode | mode |
//! | 3 | getRatchetSwitchState | | state |
//!
//! Capability flags: bit 3 means the direction can be inverted, bit 2 means
//! the wheel has a ratchet switch. Mode bits: bit 2 inverted, bit 1 high
//! resolution, bit 0 target (0 means the wheel scrolls normally, 1 means its
//! movement is sent to software over HID++ instead).
//!
//! HeyMouse only ever changes the invert bit. It writes back the resolution
//! and target bits exactly as it read them, because the Linux kernel driver
//! sets the resolution itself and scales scrolling to match: changing it
//! behind the kernel's back would make scrolling 8 times too fast or slow,
//! and changing the target would stop the wheel scrolling at all.

use crate::device::Device;
use crate::error::{Error, Result};
use crate::feature_ids::HIRES_WHEEL;
use crate::transport::Transport;

const INVERT: u8 = 1 << 2;
const HIGH_RES: u8 = 1 << 1;
const DIVERTED: u8 = 1 << 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WheelCapabilities {
    /// High-resolution steps per notch.
    pub multiplier: u8,
    pub can_invert: bool,
    pub has_ratchet_switch: bool,
    pub ratchets_per_turn: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WheelState {
    pub inverted: bool,
    pub high_resolution: bool,
    pub diverted: bool,
    raw: u8,
}

impl WheelState {
    fn from_byte(raw: u8) -> WheelState {
        WheelState {
            inverted: raw & INVERT != 0,
            high_resolution: raw & HIGH_RES != 0,
            diverted: raw & DIVERTED != 0,
            raw,
        }
    }
}

impl<T: Transport> Device<T> {
    /// What the wheel can do. Read only.
    pub fn wheel_capabilities(&mut self) -> Result<WheelCapabilities> {
        let reply = self.call(HIRES_WHEEL, 0, &[])?;
        let p = reply.params();
        Ok(WheelCapabilities {
            multiplier: p[0],
            can_invert: p[1] & (1 << 3) != 0,
            has_ratchet_switch: p[1] & (1 << 2) != 0,
            ratchets_per_turn: p[2],
        })
    }

    /// The wheel's mode now. Read only.
    pub fn wheel_state(&mut self) -> Result<WheelState> {
        let reply = self.call(HIRES_WHEEL, 1, &[])?;
        Ok(WheelState::from_byte(reply.params()[0]))
    }

    /// Sets the wheel's scroll direction ("natural scrolling" when true).
    /// Leaves every other bit of the mode as it was. Sends nothing if the
    /// wheel can't be inverted or is already set that way.
    pub fn set_wheel_inverted(&mut self, inverted: bool) -> Result<()> {
        if !self.wheel_capabilities()?.can_invert {
            return Err(Error::Refused("this wheel's direction can't be changed"));
        }
        let state = self.wheel_state()?;
        if state.inverted == inverted {
            return Ok(());
        }
        let mode = if inverted {
            state.raw | INVERT
        } else {
            state.raw & !INVERT
        };
        self.call(HIRES_WHEEL, 2, &[mode])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::MockTransport;

    const GET_FEATURE: &[u8] = &[0x10, 0xFF, 0x00, 0x01, 0x21, 0x21];
    const AT_12: &[u8] = &[0x11, 0xFF, 0x00, 0x01, 0x0C, 0x00, 0x00];

    #[test]
    fn invert_keeps_resolution_and_target() {
        let mut mock = MockTransport::new()
            .expect(GET_FEATURE, &[AT_12])
            .expect(
                &[0x10, 0xFF, 0x0C, 0x02],
                &[&[0x11, 0xFF, 0x0C, 0x02, 0x08, 0x0C, 0x18, 0x00]],
            )
            // High resolution on, not inverted, scrolling normally.
            .expect(
                &[0x10, 0xFF, 0x0C, 0x13],
                &[&[0x11, 0xFF, 0x0C, 0x13, 0x02]],
            )
            // Only bit 2 is added: 0x02 becomes 0x06.
            .expect(
                &[0x10, 0xFF, 0x0C, 0x24, 0x06],
                &[&[0x11, 0xFF, 0x0C, 0x24, 0x06]],
            );
        let mut dev = Device::new(&mut mock, 0xFF);
        dev.set_wheel_inverted(true).unwrap();
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn already_set_sends_no_change() {
        let mut mock = MockTransport::new()
            .expect(GET_FEATURE, &[AT_12])
            .expect(
                &[0x10, 0xFF, 0x0C, 0x02],
                &[&[0x11, 0xFF, 0x0C, 0x02, 0x08, 0x0C, 0x18, 0x00]],
            )
            .expect(
                &[0x10, 0xFF, 0x0C, 0x13],
                &[&[0x11, 0xFF, 0x0C, 0x13, 0x06]],
            );
        let mut dev = Device::new(&mut mock, 0xFF);
        dev.set_wheel_inverted(true).unwrap();
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn refuses_when_wheel_cannot_invert() {
        let mut mock = MockTransport::new().expect(GET_FEATURE, &[AT_12]).expect(
            &[0x10, 0xFF, 0x0C, 0x02],
            &[&[0x11, 0xFF, 0x0C, 0x02, 0x08, 0x04, 0x18, 0x00]],
        );
        let mut dev = Device::new(&mut mock, 0xFF);
        assert!(matches!(
            dev.set_wheel_inverted(true),
            Err(Error::Refused(_))
        ));
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn reads_state() {
        let s = WheelState::from_byte(0x07);
        assert!(s.inverted && s.high_resolution && s.diverted);
        let s = WheelState::from_byte(0x00);
        assert!(!s.inverted && !s.high_resolution && !s.diverted);
    }
}
