//! SmartShift: the scroll wheel that clicks (ratchet) or spins freely, and
//! switches to free spin by itself when flicked hard.
//!
//! Two versions exist. HeyMouse uses the enhanced one when the mouse has it.
//!
//! `0x2110` SmartShift:
//!
//! | Function | Name | Params | Reply |
//! | --- | --- | --- | --- |
//! | 0 | getRatchetControlMode | | mode, auto-disengage, default auto-disengage |
//! | 1 | setRatchetControlMode | mode, auto-disengage, default auto-disengage | |
//!
//! `0x2111` SmartShift enhanced, which adds ratchet strength (torque):
//!
//! | Function | Name | Params | Reply |
//! | --- | --- | --- | --- |
//! | 0 | getCapabilities | | flags, default auto-disengage, default torque, max force |
//! | 1 | getRatchetControlMode | | mode, auto-disengage, torque |
//! | 2 | setRatchetControlMode | mode, auto-disengage, torque | mode, auto-disengage, torque |
//!
//! Mode 1 is free spin and 2 is ratchet. Auto-disengage is how hard a flick
//! switches a ratcheting wheel to free spin, from 1 to 254, in quarter turns
//! per second; 255 means never. Torque is a percentage of the maximum force.
//! In every set, 0 means "leave this as it is".
//!
//! HeyMouse never writes the third byte of the `0x2110` set, the mouse's own
//! default: it always sends 0 there, so the mouse's defaults stay as they
//! came from the factory.

use std::num::NonZeroU8;

use crate::device::Device;
use crate::error::{Error, Result};
use crate::feature_ids::{SMART_SHIFT, SMART_SHIFT_ENHANCED};
use crate::transport::Transport;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WheelMode {
    FreeSpin,
    Ratchet,
}

impl WheelMode {
    fn from_byte(b: u8) -> Result<WheelMode> {
        match b {
            1 => Ok(WheelMode::FreeSpin),
            2 => Ok(WheelMode::Ratchet),
            _ => Err(Error::UnexpectedReply("unknown wheel mode")),
        }
    }

    fn byte(self) -> u8 {
        match self {
            WheelMode::FreeSpin => 1,
            WheelMode::Ratchet => 2,
        }
    }
}

/// Auto-disengage value meaning "never switch to free spin by itself".
pub const ALWAYS_RATCHET: u8 = 0xFF;

/// The wheel's state as the mouse reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmartShift {
    pub mode: WheelMode,
    /// 1 to 254, or [`ALWAYS_RATCHET`].
    pub auto_disengage: u8,
    /// Ratchet strength in percent, on mice with the enhanced feature.
    pub torque: Option<u8>,
}

/// What the enhanced feature says the wheel can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmartShiftCapabilities {
    pub tunable_torque: bool,
    pub default_auto_disengage: u8,
    pub default_torque: u8,
}

/// A change to the wheel. `None` leaves that part as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SmartShiftChange {
    pub mode: Option<WheelMode>,
    pub auto_disengage: Option<NonZeroU8>,
    /// Percent, 1 to 100. Only on mice with tunable torque.
    pub torque: Option<NonZeroU8>,
}

impl<T: Transport> Device<T> {
    fn has_enhanced_smartshift(&mut self) -> Result<bool> {
        Ok(self.feature(SMART_SHIFT_ENHANCED)?.is_some())
    }

    /// What the enhanced SmartShift wheel can do, or `None` on mice with
    /// the older feature. Read only.
    pub fn smartshift_capabilities(&mut self) -> Result<Option<SmartShiftCapabilities>> {
        if !self.has_enhanced_smartshift()? {
            return Ok(None);
        }
        let reply = self.call(SMART_SHIFT_ENHANCED, 0, &[])?;
        let p = reply.params();
        Ok(Some(SmartShiftCapabilities {
            tunable_torque: p.first().is_some_and(|f| f & 0x01 != 0),
            default_auto_disengage: p.get(1).copied().unwrap_or(0),
            default_torque: p.get(2).copied().unwrap_or(0),
        }))
    }

    /// The wheel's mode now. Read only.
    pub fn smartshift(&mut self) -> Result<SmartShift> {
        if self.has_enhanced_smartshift()? {
            let reply = self.call(SMART_SHIFT_ENHANCED, 1, &[])?;
            let p = reply.params();
            Ok(SmartShift {
                mode: WheelMode::from_byte(p[0])?,
                auto_disengage: p[1],
                torque: Some(p[2]),
            })
        } else {
            let reply = self.call(SMART_SHIFT, 0, &[])?;
            let p = reply.params();
            Ok(SmartShift {
                mode: WheelMode::from_byte(p[0])?,
                auto_disengage: p[1],
                torque: None,
            })
        }
    }

    /// Changes the wheel. Checks the change against what the mouse supports
    /// and sends nothing if it doesn't fit.
    pub fn set_smartshift(&mut self, change: SmartShiftChange) -> Result<()> {
        let mode = change.mode.map_or(0, WheelMode::byte);
        let auto = change.auto_disengage.map_or(0, NonZeroU8::get);
        if let Some(t) = change.torque {
            if t.get() > 100 {
                return Err(Error::Refused("ratchet strength is a percentage, 1 to 100"));
            }
        }
        if self.has_enhanced_smartshift()? {
            if change.torque.is_some()
                && !self
                    .smartshift_capabilities()?
                    .is_some_and(|c| c.tunable_torque)
            {
                return Err(Error::Refused(
                    "this wheel's ratchet strength can't be changed",
                ));
            }
            let torque = change.torque.map_or(0, NonZeroU8::get);
            self.call(SMART_SHIFT_ENHANCED, 2, &[mode, auto, torque])?;
        } else {
            if change.torque.is_some() {
                return Err(Error::Refused(
                    "this wheel's ratchet strength can't be changed",
                ));
            }
            // Third byte: the mouse's stored default. Always 0, "unchanged".
            self.call(SMART_SHIFT, 1, &[mode, auto, 0])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::MockTransport;

    const ASK_ENHANCED: &[u8] = &[0x10, 0xFF, 0x00, 0x01, 0x21, 0x11];
    const NO_ENHANCED: &[u8] = &[0x11, 0xFF, 0x00, 0x01, 0x00, 0x00, 0x00];
    const ENHANCED_AT_10: &[u8] = &[0x11, 0xFF, 0x00, 0x01, 0x0A, 0x00, 0x00];

    fn nz(v: u8) -> Option<NonZeroU8> {
        NonZeroU8::new(v)
    }

    #[test]
    fn old_feature_read_and_set() {
        let mut mock = MockTransport::new()
            .expect(ASK_ENHANCED, &[NO_ENHANCED])
            .expect(
                &[0x10, 0xFF, 0x00, 0x02, 0x21, 0x10],
                &[&[0x11, 0xFF, 0x00, 0x02, 0x0B, 0x00, 0x00]],
            )
            .expect(
                &[0x10, 0xFF, 0x0B, 0x03],
                &[&[0x11, 0xFF, 0x0B, 0x03, 0x02, 0x0A, 0x0A]],
            )
            .expect(
                &[0x10, 0xFF, 0x0B, 0x14, 0x02, 0x1E, 0x00],
                &[&[0x11, 0xFF, 0x0B, 0x14]],
            );
        let mut dev = Device::new(&mut mock, 0xFF);
        assert_eq!(
            dev.smartshift().unwrap(),
            SmartShift {
                mode: WheelMode::Ratchet,
                auto_disengage: 10,
                torque: None
            }
        );
        dev.set_smartshift(SmartShiftChange {
            mode: Some(WheelMode::Ratchet),
            auto_disengage: nz(30),
            torque: None,
        })
        .unwrap();
        // Torque isn't offered by the old feature: refused, nothing sent.
        assert!(matches!(
            dev.set_smartshift(SmartShiftChange {
                torque: nz(50),
                ..Default::default()
            }),
            Err(Error::Refused(_))
        ));
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn enhanced_feature_with_torque() {
        let mut mock = MockTransport::new()
            .expect(ASK_ENHANCED, &[ENHANCED_AT_10])
            .expect(
                &[0x10, 0xFF, 0x0A, 0x12],
                &[&[0x11, 0xFF, 0x0A, 0x12, 0x01, 0xFF, 0x32]],
            )
            .expect(
                &[0x10, 0xFF, 0x0A, 0x03],
                &[&[0x11, 0xFF, 0x0A, 0x03, 0x01, 0x0A, 0x32, 0x64]],
            )
            .expect(
                &[0x10, 0xFF, 0x0A, 0x24, 0x00, 0x00, 0x46],
                &[&[0x11, 0xFF, 0x0A, 0x24, 0x02, 0x0A, 0x46]],
            );
        let mut dev = Device::new(&mut mock, 0xFF);
        assert_eq!(
            dev.smartshift().unwrap(),
            SmartShift {
                mode: WheelMode::FreeSpin,
                auto_disengage: ALWAYS_RATCHET,
                torque: Some(50)
            }
        );
        dev.set_smartshift(SmartShiftChange {
            torque: nz(70),
            ..Default::default()
        })
        .unwrap();
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn torque_over_100_is_refused_before_anything_is_sent() {
        let mut mock = MockTransport::new();
        let mut dev = Device::new(&mut mock, 0xFF);
        assert!(matches!(
            dev.set_smartshift(SmartShiftChange {
                torque: nz(150),
                ..Default::default()
            }),
            Err(Error::Refused(_))
        ));
        drop(dev);
        assert!(mock.written().is_empty());
    }
}
