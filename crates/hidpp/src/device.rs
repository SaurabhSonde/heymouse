//! A HID++ 2.0 device and the request/reply loop.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use crate::error::{Error, Hidpp10ErrorCode, Hidpp20ErrorCode, Result};
use crate::feature_ids;
use crate::report::{Report, HIDPP10_ERROR_SUB_ID, HIDPP20_ERROR_FEATURE_INDEX};
use crate::transport::Transport;

/// How long to wait for a reply by default. Receivers forward requests over
/// the air, so this is generous.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_millis(1_000);

/// How many unrelated reports (events) to keep while waiting for replies.
const EVENT_QUEUE_LIMIT: usize = 128;

/// Feature flags from the FeatureSet feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct FeatureFlags(pub u8);

impl FeatureFlags {
    pub fn obsolete(self) -> bool {
        self.0 & 0x80 != 0
    }
    pub fn hidden(self) -> bool {
        self.0 & 0x40 != 0
    }
    pub fn engineering(self) -> bool {
        self.0 & 0x20 != 0
    }
    pub fn manufacturing_deactivatable(self) -> bool {
        self.0 & 0x10 != 0
    }
    pub fn compliance_deactivatable(self) -> bool {
        self.0 & 0x08 != 0
    }
}

/// Where a feature lives on a device and which version it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FeatureInfo {
    pub id: u16,
    pub index: u8,
    pub flags: FeatureFlags,
    pub version: u8,
}

/// One HID++ device: a mouse on a receiver slot, or a directly connected
/// mouse (Bluetooth or cable, device index `0xFF`).
///
/// All requests go through [`Device::call`], which looks up the feature by
/// ID and refuses any feature in [`feature_ids::FORBIDDEN`].
pub struct Device<T: Transport> {
    transport: T,
    index: u8,
    long_only: bool,
    timeout: Duration,
    next_sw_id: u8,
    events: VecDeque<Report>,
    features: HashMap<u16, FeatureInfo>,
    /// Features the device said it doesn't have. A device's feature list
    /// doesn't change while it is connected, so there's no need to ask again.
    missing: HashSet<u16>,
}

impl<T: Transport> Device<T> {
    /// Wraps a transport. `index` is `0xFF` for a direct device or `1..=6`
    /// for a receiver slot.
    pub fn new(transport: T, index: u8) -> Self {
        let mut features = HashMap::new();
        // The Root feature is always at index 0.
        features.insert(
            feature_ids::ROOT,
            FeatureInfo {
                id: feature_ids::ROOT,
                index: 0,
                flags: FeatureFlags::default(),
                version: 0,
            },
        );
        Device {
            transport,
            index,
            long_only: false,
            timeout: DEFAULT_TIMEOUT,
            next_sw_id: 1,
            events: VecDeque::new(),
            features,
            missing: HashSet::new(),
        }
    }

    /// Sends every request as a long report. Bluetooth mice usually need
    /// this because they do not accept short reports.
    pub fn with_long_only(mut self, long_only: bool) -> Self {
        self.long_only = long_only;
        self
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn index(&self) -> u8 {
        self.index
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Takes the events (reports the device sent on its own) that arrived
    /// while waiting for replies.
    pub fn take_events(&mut self) -> Vec<Report> {
        self.events.drain(..).collect()
    }

    /// Features found so far, by ID.
    pub fn known_features(&self) -> &HashMap<u16, FeatureInfo> {
        &self.features
    }

    pub(crate) fn remember(&mut self, info: FeatureInfo) {
        self.features.insert(info.id, info);
    }

    pub(crate) fn remember_missing(&mut self, feature_id: u16) {
        self.missing.insert(feature_id);
    }

    pub(crate) fn known_missing(&self, feature_id: u16) -> bool {
        self.missing.contains(&feature_id)
    }

    /// Calls `function` of feature `feature_id` with `params` and returns
    /// the reply. Looks the feature up first if needed.
    ///
    /// Fails with [`Error::FeatureNotSupported`] if the device lacks the
    /// feature, and refuses forbidden features without sending anything.
    pub fn call(&mut self, feature_id: u16, function: u8, params: &[u8]) -> Result<Report> {
        if feature_ids::is_forbidden(feature_id) {
            return Err(Error::FeatureNotSupported(feature_id));
        }
        let index = match self.features.get(&feature_id) {
            Some(info) => info.index,
            None => {
                let info = self
                    .feature(feature_id)?
                    .ok_or(Error::FeatureNotSupported(feature_id))?;
                info.index
            }
        };
        self.request(index, function, params)
    }

    /// Sends one request by feature index and waits for its reply. Kept
    /// private to the crate so that outside code always goes through
    /// [`Device::call`] and the forbidden-feature check.
    pub(crate) fn request(
        &mut self,
        feature_index: u8,
        function: u8,
        params: &[u8],
    ) -> Result<Report> {
        let sw_id = self.next_sw_id;
        // Software IDs 1..=15; 0 is reserved for device events.
        self.next_sw_id = if self.next_sw_id >= 0x0F {
            1
        } else {
            self.next_sw_id + 1
        };

        let req = Report::request(
            self.index,
            feature_index,
            function,
            sw_id,
            params,
            self.long_only,
        )?;
        self.transport.write(req.as_bytes())?;

        let deadline = Instant::now() + self.timeout;
        let mut buf = [0u8; 64];
        loop {
            let now = Instant::now();
            if now >= deadline {
                return Err(Error::Timeout);
            }
            let n = self.transport.read(&mut buf, deadline - now)?;
            if n == 0 {
                return Err(Error::Timeout);
            }
            let Ok(reply) = Report::parse(&buf[..n]) else {
                // Not a HID++ report (for example a plain mouse report on a
                // shared node). Ignore it.
                continue;
            };
            match classify(&req, &reply) {
                Match::Reply => return Ok(reply),
                Match::Error20(code) => return Err(Error::Hidpp20(code)),
                Match::Error10(code) => return Err(Error::Hidpp10(code)),
                Match::Other => {
                    if self.events.len() >= EVENT_QUEUE_LIMIT {
                        self.events.pop_front();
                    }
                    self.events.push_back(reply);
                }
            }
        }
    }
}

enum Match {
    Reply,
    Error20(Hidpp20ErrorCode),
    Error10(Hidpp10ErrorCode),
    Other,
}

fn classify(req: &Report, reply: &Report) -> Match {
    if reply.device_index() != req.device_index() {
        return Match::Other;
    }
    // An error reply moves the original feature index into byte 3 and the
    // original function/software ID byte into byte 4, then the error code.
    let p = reply.params();
    let echoes_request = reply.func_sw() == req.feature_index() && p[0] == req.func_sw();
    match reply.feature_index() {
        HIDPP20_ERROR_FEATURE_INDEX if echoes_request => {
            Match::Error20(Hidpp20ErrorCode::from(p[1]))
        }
        HIDPP10_ERROR_SUB_ID if echoes_request => Match::Error10(Hidpp10ErrorCode::from(p[1])),
        fi if fi == req.feature_index() && reply.func_sw() == req.func_sw() => Match::Reply,
        _ => Match::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::MockTransport;

    #[test]
    fn reply_matches_by_index_feature_and_sw_id() {
        let mock = MockTransport::new().expect(
            &[0x10, 0x01, 0x00, 0x11, 0x00, 0x00, 0x5A],
            &[
                // An unrelated event from the mouse arrives first.
                &[0x11, 0x01, 0x04, 0x00, 0x00, 0xC3],
                // A reply for another device slot.
                &[0x10, 0x02, 0x00, 0x11, 0x04, 0x05, 0x5A],
                // The real reply.
                &[0x11, 0x01, 0x00, 0x11, 0x04, 0x05, 0x5A],
            ],
        );
        let mut dev = Device::new(mock, 0x01);
        let reply = dev.request(0x00, 0x1, &[0, 0, 0x5A]).unwrap();
        assert_eq!(&reply.params()[..3], &[4, 5, 0x5A]);
        let events = dev.take_events();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].feature_index(), 0x04);
    }

    #[test]
    fn hidpp20_error_is_typed() {
        let mock = MockTransport::new().expect(
            &[0x10, 0xFF, 0x05, 0x31],
            &[&[0x11, 0xFF, 0xFF, 0x05, 0x31, 0x02]],
        );
        let mut dev = Device::new(mock, 0xFF);
        let err = dev.request(0x05, 0x3, &[]).unwrap_err();
        assert!(matches!(
            err,
            Error::Hidpp20(Hidpp20ErrorCode::InvalidArgument)
        ));
    }

    #[test]
    fn hidpp10_error_is_typed() {
        let mock = MockTransport::new().expect(
            &[0x10, 0x03, 0x00, 0x11, 0x00, 0x00, 0x5A],
            &[&[0x10, 0x03, 0x8F, 0x00, 0x11, 0x09]],
        );
        let mut dev = Device::new(mock, 0x03);
        let err = dev.request(0x00, 0x1, &[0, 0, 0x5A]).unwrap_err();
        assert!(matches!(
            err,
            Error::Hidpp10(Hidpp10ErrorCode::ResourceError)
        ));
    }

    #[test]
    fn no_reply_is_a_timeout() {
        let mock = MockTransport::new().expect(&[0x10, 0x01, 0x00, 0x11], &[]);
        let mut dev = Device::new(mock, 0x01);
        assert!(matches!(dev.request(0, 1, &[]), Err(Error::Timeout)));
    }

    #[test]
    fn software_id_cycles_and_skips_zero() {
        let mut mock = MockTransport::new();
        for i in 0..16u8 {
            let sw = (i % 15) + 1;
            mock = mock.expect(
                &[0x10, 0xFF, 0x00, 0x10 | sw],
                &[&[0x10, 0xFF, 0x00, 0x10 | sw]],
            );
        }
        let mut dev = Device::new(mock, 0xFF);
        for _ in 0..16 {
            dev.request(0, 1, &[]).unwrap();
        }
        assert!(dev.transport().is_done());
    }

    #[test]
    fn forbidden_features_are_never_sent() {
        let mock = MockTransport::new();
        let mut dev = Device::new(mock, 0xFF);
        for id in feature_ids::FORBIDDEN {
            assert!(matches!(
                dev.call(*id, 0, &[]),
                Err(Error::FeatureNotSupported(_))
            ));
        }
        assert!(dev.transport().written().is_empty());
    }

    #[test]
    fn flags() {
        let f = FeatureFlags(0xC0);
        assert!(f.obsolete() && f.hidden() && !f.engineering());
    }
}
