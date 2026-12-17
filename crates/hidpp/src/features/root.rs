//! Root feature (`0x0000`), always at feature index 0.
//!
//! | Function | Name | Params | Reply |
//! | --- | --- | --- | --- |
//! | 0 | getFeature | feature ID (2 bytes, big endian) | index, flags, version |
//! | 1 | getProtocolVersion | 0, 0, ping byte | major, minor, ping byte |

use crate::device::{Device, FeatureFlags, FeatureInfo};
use crate::error::{Error, Hidpp10ErrorCode, Result};
use crate::transport::Transport;

/// The byte echoed back by a ping. Any value works; this one is easy to spot
/// in a capture.
pub const PING_BYTE: u8 = 0x5A;

/// HID++ protocol version of a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProtocolVersion {
    pub major: u8,
    pub minor: u8,
}

impl ProtocolVersion {
    /// HID++ 2.0 or newer: has features.
    pub fn has_features(self) -> bool {
        self.major >= 2
    }
}

impl<T: Transport> Device<T> {
    /// Pings the device and returns its protocol version.
    ///
    /// HID++ 1.0 devices (and receivers) do not know this function and
    /// answer with an "invalid sub ID" error, which is reported as 1.0. If
    /// the slot is empty or the mouse is asleep, the receiver answers with
    /// another HID++ 1.0 error, which is returned as is.
    pub fn protocol_version(&mut self) -> Result<ProtocolVersion> {
        match self.request(0x00, 0x1, &[0x00, 0x00, PING_BYTE]) {
            Ok(reply) => {
                let p = reply.params();
                if p[2] != PING_BYTE {
                    return Err(Error::UnexpectedReply("ping byte not echoed"));
                }
                Ok(ProtocolVersion {
                    major: p[0],
                    minor: p[1],
                })
            }
            Err(Error::Hidpp10(Hidpp10ErrorCode::InvalidSubId)) => {
                Ok(ProtocolVersion { major: 1, minor: 0 })
            }
            Err(e) => Err(e),
        }
    }

    /// Looks up where a feature lives. Returns `None` if the device does not
    /// have it. The result is remembered for [`Device::call`].
    pub fn feature(&mut self, feature_id: u16) -> Result<Option<FeatureInfo>> {
        if let Some(info) = self.known_features().get(&feature_id) {
            return Ok(Some(*info));
        }
        if self.known_missing(feature_id) {
            return Ok(None);
        }
        let [hi, lo] = feature_id.to_be_bytes();
        let reply = self.request(0x00, 0x0, &[hi, lo])?;
        let p = reply.params();
        // Index 0 means "not supported" for every feature but Root itself.
        if p[0] == 0 {
            self.remember_missing(feature_id);
            return Ok(None);
        }
        let info = FeatureInfo {
            id: feature_id,
            index: p[0],
            flags: FeatureFlags(p[1]),
            version: p[2],
        };
        self.remember(info);
        Ok(Some(info))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature_ids;
    use crate::transport::MockTransport;

    #[test]
    fn ping_reports_version() {
        let mock = MockTransport::new().expect(
            &[0x10, 0x01, 0x00, 0x11, 0x00, 0x00, 0x5A],
            &[&[0x11, 0x01, 0x00, 0x11, 0x04, 0x05, 0x5A]],
        );
        let mut dev = Device::new(mock, 1);
        let v = dev.protocol_version().unwrap();
        assert_eq!(v, ProtocolVersion { major: 4, minor: 5 });
        assert!(v.has_features());
    }

    #[test]
    fn hidpp10_device_reports_1_0() {
        let mock = MockTransport::new().expect(
            &[0x10, 0xFF, 0x00, 0x11, 0x00, 0x00, 0x5A],
            &[&[0x10, 0xFF, 0x8F, 0x00, 0x11, 0x01]],
        );
        let mut dev = Device::new(mock, 0xFF);
        let v = dev.protocol_version().unwrap();
        assert_eq!(v, ProtocolVersion { major: 1, minor: 0 });
        assert!(!v.has_features());
    }

    #[test]
    fn missing_ping_echo_is_an_error() {
        let mock = MockTransport::new().expect(
            &[0x10, 0x01, 0x00, 0x11, 0x00, 0x00, 0x5A],
            &[&[0x11, 0x01, 0x00, 0x11, 0x04, 0x05, 0x00]],
        );
        let mut dev = Device::new(mock, 1);
        assert!(matches!(
            dev.protocol_version(),
            Err(Error::UnexpectedReply(_))
        ));
    }

    #[test]
    fn feature_lookup_is_cached_and_used_by_call() {
        let mock = MockTransport::new()
            // getFeature(0x2201) -> index 0x0B, version 2
            .expect(
                &[0x10, 0x02, 0x00, 0x01, 0x22, 0x01],
                &[&[0x11, 0x02, 0x00, 0x01, 0x0B, 0x00, 0x02]],
            )
            // call(0x2201, fn 1) goes straight to index 0x0B
            .expect(
                &[0x10, 0x02, 0x0B, 0x12, 0x00],
                &[&[0x11, 0x02, 0x0B, 0x12, 0x00, 0x06, 0x40]],
            );
        let mut dev = Device::new(mock, 2);
        let info = dev.feature(feature_ids::ADJUSTABLE_DPI).unwrap().unwrap();
        assert_eq!(info.index, 0x0B);
        assert_eq!(info.version, 2);
        // Second lookup is served from the cache: no write.
        dev.feature(feature_ids::ADJUSTABLE_DPI).unwrap();
        let reply = dev.call(feature_ids::ADJUSTABLE_DPI, 1, &[0]).unwrap();
        assert_eq!(&reply.params()[..3], &[0x00, 0x06, 0x40]);
        assert!(dev.transport().is_done());
    }

    #[test]
    fn unsupported_feature_is_none() {
        let mock = MockTransport::new().expect(
            &[0x10, 0xFF, 0x00, 0x01, 0x19, 0xB0],
            &[&[0x11, 0xFF, 0x00, 0x01, 0x00, 0x00, 0x00]],
        );
        let mut dev = Device::new(mock, 0xFF);
        assert_eq!(dev.feature(feature_ids::HAPTIC).unwrap(), None);
    }
}
