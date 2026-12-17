//! Unified battery feature (`0x1004`).
//!
//! | Function | Name | Reply |
//! | --- | --- | --- |
//! | 0 | getCapabilities | supported levels, flags |
//! | 1 | getStatus | charge %, level, charging status, external power |

use crate::device::Device;
use crate::error::Result;
use crate::feature_ids::UNIFIED_BATTERY;
use crate::transport::Transport;

/// Coarse battery level, for mice that don't report a percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BatteryLevel {
    Critical,
    Low,
    Good,
    Full,
    Unknown,
}

/// Charging state as the mouse reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Charging {
    Discharging,
    Charging,
    ChargingSlow,
    Full,
    Error,
    Other(u8),
}

/// Battery status from `getStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Battery {
    /// Charge in percent, if the mouse reports one (0 means it does not).
    pub percent: Option<u8>,
    pub level: BatteryLevel,
    pub charging: Charging,
}

impl Battery {
    /// Parses the first three parameter bytes of a `getStatus` reply.
    pub fn parse(p: &[u8]) -> Battery {
        let percent = match p.first().copied() {
            Some(0) | None => None,
            Some(v) => Some(v.min(100)),
        };
        let flags = p.get(1).copied().unwrap_or(0);
        // The level byte is a bit mask; the highest set bit wins.
        let level = if flags & 0x08 != 0 {
            BatteryLevel::Full
        } else if flags & 0x04 != 0 {
            BatteryLevel::Good
        } else if flags & 0x02 != 0 {
            BatteryLevel::Low
        } else if flags & 0x01 != 0 {
            BatteryLevel::Critical
        } else {
            BatteryLevel::Unknown
        };
        let charging = match p.get(2).copied().unwrap_or(0) {
            0 => Charging::Discharging,
            1 => Charging::Charging,
            2 => Charging::ChargingSlow,
            3 => Charging::Full,
            4 => Charging::Error,
            other => Charging::Other(other),
        };
        Battery {
            percent,
            level,
            charging,
        }
    }
}

impl<T: Transport> Device<T> {
    /// Reads the battery status. Read only.
    pub fn battery(&mut self) -> Result<Battery> {
        Ok(Battery::parse(
            self.call(UNIFIED_BATTERY, 0x1, &[])?.params(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_status() {
        let b = Battery::parse(&[85, 0x04, 0x00]);
        assert_eq!(b.percent, Some(85));
        assert_eq!(b.level, BatteryLevel::Good);
        assert_eq!(b.charging, Charging::Discharging);

        let b = Battery::parse(&[0, 0x02, 0x01]);
        assert_eq!(b.percent, None);
        assert_eq!(b.level, BatteryLevel::Low);
        assert_eq!(b.charging, Charging::Charging);

        let b = Battery::parse(&[250, 0x0C, 0x03]);
        assert_eq!(b.percent, Some(100));
        assert_eq!(b.level, BatteryLevel::Full);
        assert_eq!(b.charging, Charging::Full);
    }
}
