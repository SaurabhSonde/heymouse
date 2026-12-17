//! Probing a node for the mice behind it.

use std::time::Duration;

use crate::device::Device;
use crate::error::{Error, Result};
use crate::features::battery::Battery;
use crate::features::device_name::DeviceKind;
use crate::features::root::ProtocolVersion;
use crate::transport::Transport;

/// How long to wait for each slot while probing. Empty receiver slots
/// usually answer with an error at once; a sleeping mouse times out.
pub const PROBE_TIMEOUT: Duration = Duration::from_millis(400);

/// What we learned about one device slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSummary {
    pub index: u8,
    pub protocol: ProtocolVersion,
    pub name: Option<String>,
    pub kind: Option<DeviceKind>,
    pub battery: Option<Battery>,
}

/// Pings one slot and, if a HID++ 2.0 device answers, reads its name, type
/// and battery. Returns `Ok(None)` for an empty or sleeping slot. Read only.
pub fn probe_slot<T: Transport>(
    transport: T,
    index: u8,
    long_only: bool,
) -> Result<Option<DeviceSummary>> {
    let mut dev = Device::new(transport, index)
        .with_long_only(long_only)
        .with_timeout(PROBE_TIMEOUT);
    let protocol = match dev.protocol_version() {
        Ok(v) => v,
        // Empty slot, unpaired or asleep.
        Err(Error::Timeout | Error::Hidpp10(_)) => return Ok(None),
        Err(e) => return Err(e),
    };
    if !protocol.has_features() {
        return Ok(Some(DeviceSummary {
            index,
            protocol,
            name: None,
            kind: None,
            battery: None,
        }));
    }
    // Each of these is optional: a missing feature just leaves it empty.
    let name = dev.device_name().ok();
    let kind = dev.device_kind().ok();
    let battery = dev.battery().ok();
    Ok(Some(DeviceSummary {
        index,
        protocol,
        name,
        kind,
        battery,
    }))
}

/// How many times [`probe_slot_retrying`] asks a directly connected mouse.
pub const DIRECT_PROBE_TRIES: u32 = 3;

/// Pause between tries, so a Bluetooth mouse that was asleep has time to
/// wake up and reconnect.
pub const RETRY_PAUSE: Duration = Duration::from_millis(250);

/// Like [`probe_slot`], but asks again when nothing answers. A mouse on
/// Bluetooth often misses the first request after it has been idle, while
/// it wakes up; one timeout then means "asleep", not "not there". Each try
/// is the same read-only ping. Receiver slots get one try, since an empty
/// slot answers at once and six slots times three tries would be slow.
pub fn probe_slot_retrying<T: Transport>(
    transport: &mut T,
    index: u8,
    long_only: bool,
    tries: u32,
    pause: Duration,
) -> Result<Option<DeviceSummary>> {
    let mut last = Ok(None);
    for attempt in 0..tries.max(1) {
        if attempt > 0 {
            std::thread::sleep(pause);
        }
        last = probe_slot(&mut *transport, index, long_only);
        if !matches!(last, Ok(None)) {
            return last;
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::MockTransport;

    #[test]
    fn empty_slot_is_none() {
        let mut mock = MockTransport::new().expect(
            &[0x10, 0x03, 0x00, 0x11, 0x00, 0x00, 0x5A],
            &[&[0x10, 0x03, 0x8F, 0x00, 0x11, 0x08]],
        );
        assert_eq!(probe_slot(&mut mock, 3, false).unwrap(), None);
        assert!(mock.is_done());
    }

    #[test]
    fn sleeping_mouse_is_none() {
        let mut mock =
            MockTransport::new().expect(&[0x10, 0x02, 0x00, 0x11, 0x00, 0x00, 0x5A], &[]);
        assert_eq!(probe_slot(&mut mock, 2, false).unwrap(), None);
    }

    #[test]
    fn retries_a_mouse_that_was_asleep() {
        let ping = [0x11, 0xFF, 0x00, 0x11, 0x00, 0x00, 0x5A];
        let mut mock = MockTransport::new()
            // First ping: no answer while the mouse wakes up.
            .expect(&ping, &[])
            // Second ping: a HID++ 1.0 answer, so we stop there.
            .expect(&ping, &[&[0x10, 0xFF, 0x8F, 0x00, 0x11, 0x01]]);
        let s = probe_slot_retrying(&mut mock, 0xFF, true, 3, Duration::ZERO)
            .unwrap()
            .unwrap();
        assert_eq!(s.protocol.major, 1);
        assert!(mock.is_done());
    }

    #[test]
    fn gives_up_after_the_last_try() {
        let ping = [0x11, 0xFF, 0x00, 0x11, 0x00, 0x00, 0x5A];
        let mut mock = MockTransport::new().expect(&ping, &[]).expect(&ping, &[]);
        assert_eq!(
            probe_slot_retrying(&mut mock, 0xFF, true, 2, Duration::ZERO).unwrap(),
            None
        );
        assert!(mock.is_done());
    }

    #[test]
    fn reads_a_mouse() {
        let mut mock = MockTransport::new()
            // ping
            .expect(
                &[0x11, 0xFF, 0x00, 0x11, 0x00, 0x00, 0x5A],
                &[&[0x11, 0xFF, 0x00, 0x11, 0x04, 0x05, 0x5A]],
            )
            // getFeature(0x0005) -> index 2
            .expect(
                &[0x11, 0xFF, 0x00, 0x02, 0x00, 0x05],
                &[&[0x11, 0xFF, 0x00, 0x02, 0x02, 0x00, 0x00]],
            )
            // name length 4
            .expect(&[0x11, 0xFF, 0x02, 0x03], &[&[0x11, 0xFF, 0x02, 0x03, 4]])
            .expect(
                &[0x11, 0xFF, 0x02, 0x14, 0x00],
                &[&[0x11, 0xFF, 0x02, 0x14, b'M', b'X', b' ', b'4']],
            )
            // type: mouse
            .expect(&[0x11, 0xFF, 0x02, 0x25], &[&[0x11, 0xFF, 0x02, 0x25, 3]])
            // getFeature(0x1004) -> index 6
            .expect(
                &[0x11, 0xFF, 0x00, 0x06, 0x10, 0x04],
                &[&[0x11, 0xFF, 0x00, 0x06, 0x06, 0x00, 0x03]],
            )
            .expect(
                &[0x11, 0xFF, 0x06, 0x17],
                &[&[0x11, 0xFF, 0x06, 0x17, 72, 0x04, 0x00]],
            );
        let s = probe_slot(&mut mock, 0xFF, true).unwrap().unwrap();
        assert_eq!(s.name.as_deref(), Some("MX 4"));
        assert_eq!(s.kind, Some(DeviceKind::Mouse));
        assert_eq!(s.battery.unwrap().percent, Some(72));
        assert!(mock.is_done());
    }
}
