//! Device name and type feature (`0x0005`).
//!
//! | Function | Name | Params | Reply |
//! | --- | --- | --- | --- |
//! | 0 | getDeviceNameCount | none | name length in bytes |
//! | 1 | getDeviceName | char index | the next chunk of the name |
//! | 2 | getDeviceType | none | device type |

use crate::device::Device;
use crate::error::{Error, Result};
use crate::feature_ids::DEVICE_NAME;
use crate::transport::Transport;

/// What kind of device this is, as the device reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    Keyboard,
    RemoteControl,
    Numpad,
    Mouse,
    Touchpad,
    Trackball,
    Presenter,
    Receiver,
    Other(u8),
}

impl From<u8> for DeviceKind {
    fn from(v: u8) -> Self {
        match v {
            0 => DeviceKind::Keyboard,
            1 => DeviceKind::RemoteControl,
            2 => DeviceKind::Numpad,
            3 => DeviceKind::Mouse,
            4 => DeviceKind::Touchpad,
            5 => DeviceKind::Trackball,
            6 => DeviceKind::Presenter,
            7 => DeviceKind::Receiver,
            other => DeviceKind::Other(other),
        }
    }
}

impl DeviceKind {
    /// True for anything HeyMouse can configure: mice and trackballs.
    pub fn is_pointer(self) -> bool {
        matches!(self, DeviceKind::Mouse | DeviceKind::Trackball)
    }
}

/// The longest name we accept, to stop a broken reply from looping forever.
const MAX_NAME_LEN: u8 = 64;

impl<T: Transport> Device<T> {
    /// Reads the marketing name, for example "MX Master 4".
    pub fn device_name(&mut self) -> Result<String> {
        let len = self.call(DEVICE_NAME, 0x0, &[])?.params()[0].min(MAX_NAME_LEN);
        let mut name = Vec::with_capacity(usize::from(len));
        while name.len() < usize::from(len) {
            let reply = self.call(DEVICE_NAME, 0x1, &[name.len() as u8])?;
            let want = usize::from(len) - name.len();
            let chunk = &reply.params()[..want.min(reply.params().len())];
            if chunk.is_empty() {
                return Err(Error::UnexpectedReply("empty name chunk"));
            }
            name.extend_from_slice(chunk);
        }
        // Names are ASCII in practice; be forgiving and stop at a NUL.
        let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
        Ok(String::from_utf8_lossy(&name[..end]).trim().to_string())
    }

    /// Reads the device type.
    pub fn device_kind(&mut self) -> Result<DeviceKind> {
        Ok(DeviceKind::from(
            self.call(DEVICE_NAME, 0x2, &[])?.params()[0],
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::MockTransport;

    fn with_feature(mock: MockTransport) -> MockTransport {
        // getFeature(0x0005) -> index 2
        mock.expect(
            &[0x10, 0xFF, 0x00, 0x01, 0x00, 0x05],
            &[&[0x11, 0xFF, 0x00, 0x01, 0x02, 0x00, 0x00]],
        )
    }

    #[test]
    fn reads_name_in_chunks() {
        let name = b"MX Master 4 for Business";
        let mut first = vec![0x11, 0xFF, 0x02, 0x13];
        first.extend_from_slice(&name[..16]);
        let mut second = vec![0x11, 0xFF, 0x02, 0x14];
        second.extend_from_slice(&name[16..]);
        let mock = with_feature(MockTransport::new())
            .expect(
                &[0x10, 0xFF, 0x02, 0x02],
                &[&[0x11, 0xFF, 0x02, 0x02, name.len() as u8]],
            )
            .expect(&[0x10, 0xFF, 0x02, 0x13, 0x00], &[&first])
            .expect(&[0x10, 0xFF, 0x02, 0x14, 16], &[&second]);
        let mut dev = Device::new(mock, 0xFF);
        assert_eq!(dev.device_name().unwrap(), "MX Master 4 for Business");
    }

    #[test]
    fn reads_kind() {
        let mock = with_feature(MockTransport::new()).expect(
            &[0x10, 0xFF, 0x02, 0x22],
            &[&[0x11, 0xFF, 0x02, 0x22, 0x03]],
        );
        let mut dev = Device::new(mock, 0xFF);
        let kind = dev.device_kind().unwrap();
        assert_eq!(kind, DeviceKind::Mouse);
        assert!(kind.is_pointer());
        assert!(!DeviceKind::Keyboard.is_pointer());
    }
}
