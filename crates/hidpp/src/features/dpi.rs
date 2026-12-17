//! Adjustable DPI (`0x2201`): how far the pointer moves per inch of mouse
//! movement.
//!
//! | Function | Name | Params | Reply |
//! | --- | --- | --- | --- |
//! | 0 | getSensorCount | | count |
//! | 1 | getSensorDpiList | sensor | sensor, then up to 7 big-endian values |
//! | 2 | getSensorDpi | sensor | sensor, DPI (BE), default DPI (BE) |
//! | 3 | setSensorDpi | sensor, DPI (BE) | sensor, DPI (BE) |
//!
//! The list holds plain DPI values and range markers. A marker is
//! `0xE000 | step`: it means "every `step` from the value before me up to the
//! value after me". A `0x0000` ends the list early. For example
//! `0x00C8 0xE032 0x1F40` is 200 to 8000 in steps of 50.
//!
//! HeyMouse only sets a DPI the mouse listed, and re-applies its own setting
//! on every reconnect rather than relying on the mouse to keep it.

use crate::device::Device;
use crate::error::{Error, Result};
use crate::feature_ids::ADJUSTABLE_DPI;
use crate::transport::Transport;

/// DPI values a sensor accepts: a run from `min` to `max` in steps of
/// `step`, or a single value when `step` is 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DpiRange {
    pub min: u16,
    pub max: u16,
    pub step: u16,
}

impl DpiRange {
    pub fn contains(&self, dpi: u16) -> bool {
        if dpi < self.min || dpi > self.max {
            return false;
        }
        if self.step == 0 {
            return dpi == self.min;
        }
        // The top of a range is allowed even when it isn't on the step grid.
        (dpi - self.min).is_multiple_of(self.step) || dpi == self.max
    }
}

/// Every DPI a sensor accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpiList {
    pub ranges: Vec<DpiRange>,
}

impl DpiList {
    /// Parses the values after the echoed sensor index in a
    /// `getSensorDpiList` reply.
    pub fn parse(bytes: &[u8]) -> Result<DpiList> {
        let values: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .take_while(|&v| v != 0)
            .collect();
        let mut ranges: Vec<DpiRange> = Vec::new();
        let mut i = 0;
        while i < values.len() {
            let v = values[i];
            if v >> 13 == 0b111 {
                let step = v & 0x1FFF;
                // A marker needs a value before it (the start, already pushed
                // as a single value) and a value after it (the end).
                let start = match ranges.pop() {
                    Some(r) if r.step == 0 => r.min,
                    _ => return Err(Error::UnexpectedReply("DPI range without a start")),
                };
                let end = *values
                    .get(i + 1)
                    .ok_or(Error::UnexpectedReply("DPI range without an end"))?;
                if step == 0 || end >> 13 == 0b111 || end < start {
                    return Err(Error::UnexpectedReply("malformed DPI range"));
                }
                ranges.push(DpiRange {
                    min: start,
                    max: end,
                    step,
                });
                i += 2;
            } else {
                ranges.push(DpiRange {
                    min: v,
                    max: v,
                    step: 0,
                });
                i += 1;
            }
        }
        if ranges.is_empty() {
            return Err(Error::UnexpectedReply("empty DPI list"));
        }
        ranges.sort_by_key(|r| r.min);
        Ok(DpiList { ranges })
    }

    pub fn contains(&self, dpi: u16) -> bool {
        self.ranges.iter().any(|r| r.contains(dpi))
    }

    pub fn min(&self) -> u16 {
        self.ranges.iter().map(|r| r.min).min().unwrap_or(0)
    }

    pub fn max(&self) -> u16 {
        self.ranges.iter().map(|r| r.max).max().unwrap_or(0)
    }

    /// The accepted DPI closest to `dpi`, for snapping a slider.
    pub fn nearest(&self, dpi: u16) -> u16 {
        let mut best = self.min();
        let dist = |a: u16| (i32::from(a) - i32::from(dpi)).unsigned_abs();
        for r in &self.ranges {
            let mut candidates = vec![r.min, r.max];
            if r.step > 0 && dpi > r.min && dpi < r.max {
                let below = r.min + (dpi - r.min) / r.step * r.step;
                candidates.push(below);
                if let Some(above) = below.checked_add(r.step) {
                    if above <= r.max {
                        candidates.push(above);
                    }
                }
            }
            for c in candidates {
                if dist(c) < dist(best) {
                    best = c;
                }
            }
        }
        best
    }
}

/// A sensor's DPI right now, and the mouse's own default if it reports one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DpiSetting {
    pub dpi: u16,
    pub default: Option<u16>,
}

impl<T: Transport> Device<T> {
    /// How many sensors the mouse has. Almost always 1. Read only.
    pub fn dpi_sensor_count(&mut self) -> Result<u8> {
        Ok(self
            .call(ADJUSTABLE_DPI, 0, &[])?
            .params()
            .first()
            .copied()
            .unwrap_or(0))
    }

    /// Every DPI the sensor accepts. Read only.
    pub fn dpi_list(&mut self, sensor: u8) -> Result<DpiList> {
        let reply = self.call(ADJUSTABLE_DPI, 1, &[sensor])?;
        DpiList::parse(reply.params().get(1..).unwrap_or(&[]))
    }

    /// The sensor's DPI now. Read only.
    pub fn dpi(&mut self, sensor: u8) -> Result<DpiSetting> {
        let reply = self.call(ADJUSTABLE_DPI, 2, &[sensor])?;
        let p = reply.params();
        if p.len() < 5 {
            return Err(Error::UnexpectedReply("short getSensorDpi reply"));
        }
        let dpi = u16::from_be_bytes([p[1], p[2]]);
        let default = u16::from_be_bytes([p[3], p[4]]);
        Ok(DpiSetting {
            dpi,
            default: (default != 0).then_some(default),
        })
    }

    /// Sets the sensor's DPI. Checks it against the mouse's own list first
    /// and sends nothing if the mouse doesn't accept it.
    pub fn set_dpi(&mut self, sensor: u8, dpi: u16) -> Result<()> {
        if !self.dpi_list(sensor)?.contains(dpi) {
            return Err(Error::Refused("this mouse doesn't offer that DPI"));
        }
        let [hi, lo] = dpi.to_be_bytes();
        self.call(ADJUSTABLE_DPI, 3, &[sensor, hi, lo])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::MockTransport;

    fn be(values: &[u16]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_be_bytes()).collect()
    }

    #[test]
    fn parses_plain_values() {
        let l = DpiList::parse(&be(&[1600, 400, 800, 0, 0])).unwrap();
        assert_eq!(l.ranges.len(), 3);
        assert_eq!((l.min(), l.max()), (400, 1600));
        assert!(l.contains(800));
        assert!(!l.contains(1000));
    }

    #[test]
    fn parses_a_range() {
        // 200 to 8000 in steps of 50, like many MX mice.
        let l = DpiList::parse(&be(&[200, 0xE000 | 50, 8000, 0])).unwrap();
        assert_eq!(
            l.ranges,
            [DpiRange {
                min: 200,
                max: 8000,
                step: 50
            }]
        );
        assert!(l.contains(200));
        assert!(l.contains(1000));
        assert!(l.contains(8000));
        assert!(!l.contains(1025));
        assert!(!l.contains(150));
        assert!(!l.contains(8050));
    }

    #[test]
    fn range_top_off_the_grid_is_allowed() {
        let l = DpiList::parse(&be(&[400, 0xE000 | 400, 1500])).unwrap();
        assert!(l.contains(1200));
        assert!(l.contains(1500));
        assert!(!l.contains(1600));
    }

    #[test]
    fn mixed_list_without_terminator() {
        let l = DpiList::parse(&be(&[100, 200, 0xE000 | 100, 1000, 4000, 8000, 16000])).unwrap();
        assert!(l.contains(100));
        assert!(l.contains(700));
        assert!(l.contains(4000));
        assert!(!l.contains(5000));
        assert_eq!(l.max(), 16000);
    }

    #[test]
    fn rejects_bad_lists() {
        assert!(DpiList::parse(&be(&[0])).is_err());
        assert!(DpiList::parse(&[]).is_err());
        assert!(DpiList::parse(&be(&[0xE000 | 50, 800])).is_err());
        assert!(DpiList::parse(&be(&[400, 0xE000 | 50])).is_err());
        assert!(DpiList::parse(&be(&[400, 0xE000, 800])).is_err());
        assert!(DpiList::parse(&be(&[800, 0xE000 | 50, 400])).is_err());
    }

    #[test]
    fn nearest_snaps_to_the_grid() {
        let l = DpiList::parse(&be(&[200, 0xE000 | 50, 8000])).unwrap();
        assert_eq!(l.nearest(1010), 1000);
        assert_eq!(l.nearest(1030), 1050);
        assert_eq!(l.nearest(10), 200);
        assert_eq!(l.nearest(9000), 8000);
        let l = DpiList::parse(&be(&[400, 800, 1600])).unwrap();
        assert_eq!(l.nearest(1100), 800);
        assert_eq!(l.nearest(1300), 1600);
    }

    const GET_FEATURE: &[u8] = &[0x10, 0xFF, 0x00, 0x01, 0x22, 0x01];
    const FEATURE_AT_9: &[u8] = &[0x11, 0xFF, 0x00, 0x01, 0x09, 0x00, 0x01];

    #[test]
    fn reads_dpi_and_default() {
        let mut mock = MockTransport::new()
            .expect(GET_FEATURE, &[FEATURE_AT_9])
            .expect(
                &[0x10, 0xFF, 0x09, 0x22, 0x00],
                &[&[0x11, 0xFF, 0x09, 0x22, 0x00, 0x03, 0xE8, 0x03, 0xE8]],
            );
        let mut dev = Device::new(&mut mock, 0xFF);
        assert_eq!(
            dev.dpi(0).unwrap(),
            DpiSetting {
                dpi: 1000,
                default: Some(1000)
            }
        );
    }

    #[test]
    fn sets_only_listed_dpi() {
        let list: &[u8] = &[
            0x11, 0xFF, 0x09, 0x12, 0x00, 0x00, 0xC8, 0xE0, 0x32, 0x1F, 0x40, 0x00, 0x00,
        ];
        // The same list again, answering the fourth request (software id 4).
        let list_again: &[u8] = &[
            0x11, 0xFF, 0x09, 0x14, 0x00, 0x00, 0xC8, 0xE0, 0x32, 0x1F, 0x40, 0x00, 0x00,
        ];
        let mut mock = MockTransport::new()
            .expect(GET_FEATURE, &[FEATURE_AT_9])
            .expect(&[0x10, 0xFF, 0x09, 0x12, 0x00], &[list])
            .expect(
                &[0x10, 0xFF, 0x09, 0x33, 0x00, 0x06, 0x40],
                &[&[0x11, 0xFF, 0x09, 0x33, 0x00, 0x06, 0x40]],
            )
            .expect(&[0x10, 0xFF, 0x09, 0x14, 0x00], &[list_again]);
        let mut dev = Device::new(&mut mock, 0xFF);
        dev.set_dpi(0, 1600).unwrap();
        // 1625 isn't on the 50 grid: refused after reading the list, before
        // any set is sent.
        assert!(matches!(dev.set_dpi(0, 1625), Err(Error::Refused(_))));
        drop(dev);
        assert!(mock.is_done());
    }
}
