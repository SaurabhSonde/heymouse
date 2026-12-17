//! HID++ report framing.
//!
//! Every HID++ message starts with the same four bytes:
//!
//! | Byte | Meaning |
//! | --- | --- |
//! | 0 | Report ID: `0x10` short, `0x11` long, `0x12` very long |
//! | 1 | Device index: `0xFF` for a directly connected device (USB cable or Bluetooth), `1..=6` for a device behind a Bolt or Unifying receiver |
//! | 2 | Feature index (HID++ 2.0) or sub ID (HID++ 1.0) |
//! | 3 | Function ID in the high nibble and software ID in the low nibble (HID++ 2.0), or register address (HID++ 1.0) |
//!
//! The rest of the report is parameters, zero padded to the report length.

use std::fmt;

/// Report ID of a short report (7 bytes in total, 3 parameter bytes).
pub const SHORT_REPORT_ID: u8 = 0x10;
/// Report ID of a long report (20 bytes in total, 16 parameter bytes).
pub const LONG_REPORT_ID: u8 = 0x11;
/// Report ID of a very long report (64 bytes in total, 60 parameter bytes).
pub const VERY_LONG_REPORT_ID: u8 = 0x12;

/// Device index used for a device that is connected directly rather than
/// through a receiver.
pub const DIRECT_DEVICE_INDEX: u8 = 0xFF;

/// Sub ID of a HID++ 1.0 error reply.
pub const HIDPP10_ERROR_SUB_ID: u8 = 0x8F;
/// Feature index of a HID++ 2.0 error reply.
pub const HIDPP20_ERROR_FEATURE_INDEX: u8 = 0xFF;

/// The three HID++ report sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReportKind {
    Short,
    Long,
    VeryLong,
}

impl ReportKind {
    /// The report ID byte for this kind.
    pub const fn id(self) -> u8 {
        match self {
            ReportKind::Short => SHORT_REPORT_ID,
            ReportKind::Long => LONG_REPORT_ID,
            ReportKind::VeryLong => VERY_LONG_REPORT_ID,
        }
    }

    /// Total length of the report in bytes, report ID included.
    pub const fn byte_len(self) -> usize {
        match self {
            ReportKind::Short => 7,
            ReportKind::Long => 20,
            ReportKind::VeryLong => 64,
        }
    }

    /// Number of parameter bytes after the four header bytes.
    pub const fn params_len(self) -> usize {
        self.byte_len() - 4
    }

    /// Kind for a report ID byte, if it is a HID++ report.
    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            SHORT_REPORT_ID => Some(ReportKind::Short),
            LONG_REPORT_ID => Some(ReportKind::Long),
            VERY_LONG_REPORT_ID => Some(ReportKind::VeryLong),
            _ => None,
        }
    }
}

/// Why a byte buffer is not a valid HID++ report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    /// The buffer was empty.
    Empty,
    /// The first byte is not a HID++ report ID.
    NotHidpp(u8),
    /// The buffer is shorter than its report ID requires.
    TooShort { kind: ReportKind, got: usize },
    /// The parameters do not fit in the chosen report kind.
    ParamsTooLong { kind: ReportKind, got: usize },
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::Empty => write!(f, "empty report"),
            FrameError::NotHidpp(id) => write!(f, "report ID {id:#04x} is not a HID++ report"),
            FrameError::TooShort { kind, got } => {
                write!(
                    f,
                    "{kind:?} report needs {} bytes, got {got}",
                    kind.byte_len()
                )
            }
            FrameError::ParamsTooLong { kind, got } => write!(
                f,
                "{kind:?} report holds {} parameter bytes, got {got}",
                kind.params_len()
            ),
        }
    }
}

impl std::error::Error for FrameError {}

/// One HID++ report, with its parameters already zero padded.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Report {
    kind: ReportKind,
    bytes: [u8; 64],
}

impl Report {
    /// Builds a report. `byte2` is the feature index (or HID++ 1.0 sub ID) and
    /// `byte3` the function/software ID byte (or HID++ 1.0 register address).
    pub fn new(
        kind: ReportKind,
        device_index: u8,
        byte2: u8,
        byte3: u8,
        params: &[u8],
    ) -> Result<Self, FrameError> {
        if params.len() > kind.params_len() {
            return Err(FrameError::ParamsTooLong {
                kind,
                got: params.len(),
            });
        }
        let mut bytes = [0u8; 64];
        bytes[0] = kind.id();
        bytes[1] = device_index;
        bytes[2] = byte2;
        bytes[3] = byte3;
        bytes[4..4 + params.len()].copy_from_slice(params);
        Ok(Report { kind, bytes })
    }

    /// Builds a HID++ 2.0 request. The smallest report that fits the
    /// parameters is used unless `long_only` is set; some devices (most
    /// Bluetooth mice) only accept long reports.
    pub fn request(
        device_index: u8,
        feature_index: u8,
        function: u8,
        sw_id: u8,
        params: &[u8],
        long_only: bool,
    ) -> Result<Self, FrameError> {
        let kind = if !long_only && params.len() <= ReportKind::Short.params_len() {
            ReportKind::Short
        } else if params.len() <= ReportKind::Long.params_len() {
            ReportKind::Long
        } else {
            ReportKind::VeryLong
        };
        Report::new(
            kind,
            device_index,
            feature_index,
            func_sw(function, sw_id),
            params,
        )
    }

    /// Parses a report read from a hidraw node. Extra trailing bytes are
    /// ignored; missing bytes are an error.
    pub fn parse(buf: &[u8]) -> Result<Self, FrameError> {
        let id = *buf.first().ok_or(FrameError::Empty)?;
        let kind = ReportKind::from_id(id).ok_or(FrameError::NotHidpp(id))?;
        if buf.len() < kind.byte_len() {
            return Err(FrameError::TooShort {
                kind,
                got: buf.len(),
            });
        }
        let mut bytes = [0u8; 64];
        bytes[..kind.byte_len()].copy_from_slice(&buf[..kind.byte_len()]);
        Ok(Report { kind, bytes })
    }

    pub fn kind(&self) -> ReportKind {
        self.kind
    }

    /// The bytes to write to the device, report ID included.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.kind.byte_len()]
    }

    pub fn device_index(&self) -> u8 {
        self.bytes[1]
    }

    /// Feature index (HID++ 2.0) or sub ID (HID++ 1.0).
    pub fn feature_index(&self) -> u8 {
        self.bytes[2]
    }

    /// Function/software ID byte (HID++ 2.0) or register address (HID++ 1.0).
    pub fn func_sw(&self) -> u8 {
        self.bytes[3]
    }

    /// Function ID, the high nibble of byte 3.
    pub fn function(&self) -> u8 {
        self.bytes[3] >> 4
    }

    /// Software ID, the low nibble of byte 3. Zero means the device sent
    /// this on its own (an event), not as a reply.
    pub fn sw_id(&self) -> u8 {
        self.bytes[3] & 0x0F
    }

    /// Parameter bytes, zero padded to the report length.
    pub fn params(&self) -> &[u8] {
        &self.bytes[4..self.kind.byte_len()]
    }
}

impl fmt::Debug for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Report(")?;
        for (i, b) in self.as_bytes().iter().enumerate() {
            if i > 0 {
                write!(f, " ")?;
            }
            write!(f, "{b:02x}")?;
        }
        write!(f, ")")
    }
}

/// Packs a function ID and software ID into byte 3.
pub const fn func_sw(function: u8, sw_id: u8) -> u8 {
    ((function & 0x0F) << 4) | (sw_id & 0x0F)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_request_is_padded() {
        let r = Report::request(0x01, 0x00, 0x1, 0xA, &[0, 0, 0x5A], false).unwrap();
        assert_eq!(r.as_bytes(), &[0x10, 0x01, 0x00, 0x1A, 0x00, 0x00, 0x5A]);
        assert_eq!(r.function(), 1);
        assert_eq!(r.sw_id(), 0xA);
    }

    #[test]
    fn long_only_forces_long_report() {
        let r = Report::request(0xFF, 0x00, 0x0, 0x1, &[0x00, 0x01], true).unwrap();
        assert_eq!(r.kind(), ReportKind::Long);
        assert_eq!(r.as_bytes().len(), 20);
        assert_eq!(&r.as_bytes()[..6], &[0x11, 0xFF, 0x00, 0x01, 0x00, 0x01]);
        assert!(r.as_bytes()[6..].iter().all(|&b| b == 0));
    }

    #[test]
    fn four_params_need_a_long_report() {
        let r = Report::request(1, 2, 3, 4, &[1, 2, 3, 4], false).unwrap();
        assert_eq!(r.kind(), ReportKind::Long);
    }

    #[test]
    fn too_many_params_is_an_error() {
        let err = Report::new(ReportKind::Short, 1, 0, 0, &[0; 4]).unwrap_err();
        assert_eq!(
            err,
            FrameError::ParamsTooLong {
                kind: ReportKind::Short,
                got: 4
            }
        );
    }

    #[test]
    fn parse_round_trips() {
        let bytes = [
            0x11, 0x02, 0x05, 0x1C, 0x04, 0x01, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        let r = Report::parse(&bytes).unwrap();
        assert_eq!(r.kind(), ReportKind::Long);
        assert_eq!(r.device_index(), 2);
        assert_eq!(r.feature_index(), 5);
        assert_eq!(r.function(), 1);
        assert_eq!(r.sw_id(), 0xC);
        assert_eq!(&r.params()[..3], &[4, 1, 2]);
        assert_eq!(r.as_bytes(), &bytes);
    }

    #[test]
    fn parse_ignores_trailing_bytes() {
        let mut bytes = vec![0x10, 0x01, 0x00, 0x11, 0x04, 0x05, 0x00];
        bytes.extend_from_slice(&[0xEE; 5]);
        let r = Report::parse(&bytes).unwrap();
        assert_eq!(r.as_bytes().len(), 7);
    }

    #[test]
    fn parse_rejects_bad_input() {
        assert_eq!(Report::parse(&[]).unwrap_err(), FrameError::Empty);
        assert_eq!(
            Report::parse(&[0x20, 0, 0]).unwrap_err(),
            FrameError::NotHidpp(0x20)
        );
        assert_eq!(
            Report::parse(&[0x11, 0, 0, 0]).unwrap_err(),
            FrameError::TooShort {
                kind: ReportKind::Long,
                got: 4
            }
        );
    }

    #[test]
    fn debug_prints_hex() {
        let r = Report::new(ReportKind::Short, 0xFF, 0, 0x1A, &[]).unwrap();
        assert_eq!(format!("{r:?}"), "Report(10 ff 00 1a 00 00 00)");
    }
}
