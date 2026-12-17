//! FeatureSet feature (`0x0001`): lists every feature a device has.
//!
//! | Function | Name | Params | Reply |
//! | --- | --- | --- | --- |
//! | 0 | getCount | none | number of features, not counting Root |
//! | 1 | getFeatureId | feature index | feature ID (2 bytes), flags, version |

use crate::device::{Device, FeatureFlags, FeatureInfo};
use crate::error::{Error, Result};
use crate::feature_ids;
use crate::transport::Transport;

impl<T: Transport> Device<T> {
    /// Reads every feature the device reports, Root included, in index
    /// order. Each one is remembered for [`Device::call`]. Read only.
    pub fn enumerate_features(&mut self) -> Result<Vec<FeatureInfo>> {
        let fs = self
            .feature(feature_ids::FEATURE_SET)?
            .ok_or(Error::FeatureNotSupported(feature_ids::FEATURE_SET))?;
        let count = self.request(fs.index, 0x0, &[])?.params()[0];

        let mut out = Vec::with_capacity(usize::from(count) + 1);
        for index in 0..=count {
            let reply = self.request(fs.index, 0x1, &[index])?;
            let p = reply.params();
            let info = FeatureInfo {
                id: u16::from_be_bytes([p[0], p[1]]),
                index,
                flags: FeatureFlags(p[2]),
                version: p[3],
            };
            self.remember(info);
            out.push(info);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use crate::device::Device;
    use crate::feature_ids;
    use crate::transport::MockTransport;

    #[test]
    fn enumerates_all_features() {
        let mock = MockTransport::new()
            .expect(
                &[0x10, 0x01, 0x00, 0x01, 0x00, 0x01],
                &[&[0x11, 0x01, 0x00, 0x01, 0x01, 0x00, 0x00]],
            )
            .expect(
                &[0x10, 0x01, 0x01, 0x02],
                &[&[0x11, 0x01, 0x01, 0x02, 0x02]],
            )
            .expect(
                &[0x10, 0x01, 0x01, 0x13, 0x00],
                &[&[0x11, 0x01, 0x01, 0x13, 0x00, 0x00, 0x00, 0x00]],
            )
            .expect(
                &[0x10, 0x01, 0x01, 0x14, 0x01],
                &[&[0x11, 0x01, 0x01, 0x14, 0x00, 0x01, 0x00, 0x01]],
            )
            .expect(
                &[0x10, 0x01, 0x01, 0x15, 0x02],
                &[&[0x11, 0x01, 0x01, 0x15, 0x1B, 0x04, 0x00, 0x05]],
            );
        let mut dev = Device::new(mock, 1);
        let features = dev.enumerate_features().unwrap();
        let ids: Vec<u16> = features.iter().map(|f| f.id).collect();
        assert_eq!(
            ids,
            vec![
                feature_ids::ROOT,
                feature_ids::FEATURE_SET,
                feature_ids::REPROG_CONTROLS_V4
            ]
        );
        assert_eq!(features[2].index, 2);
        assert_eq!(features[2].version, 5);
        assert!(dev.transport().is_done());
        assert_eq!(
            dev.known_features()[&feature_ids::REPROG_CONTROLS_V4].index,
            2
        );
    }
}
