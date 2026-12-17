//! Errors returned by HID++ requests.

use std::{fmt, io};

use crate::report::FrameError;

/// Error codes a HID++ 2.0 device returns in an error reply
/// (feature index `0xFF`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hidpp20ErrorCode {
    NoError,
    Unknown,
    InvalidArgument,
    OutOfRange,
    HardwareError,
    LogitechInternal,
    InvalidFeatureIndex,
    InvalidFunctionId,
    Busy,
    Unsupported,
    Other(u8),
}

impl From<u8> for Hidpp20ErrorCode {
    fn from(code: u8) -> Self {
        use Hidpp20ErrorCode::*;
        match code {
            0x00 => NoError,
            0x01 => Unknown,
            0x02 => InvalidArgument,
            0x03 => OutOfRange,
            0x04 => HardwareError,
            0x05 => LogitechInternal,
            0x06 => InvalidFeatureIndex,
            0x07 => InvalidFunctionId,
            0x08 => Busy,
            0x09 => Unsupported,
            other => Other(other),
        }
    }
}

/// Error codes a HID++ 1.0 device or receiver returns in an error reply
/// (sub ID `0x8F`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hidpp10ErrorCode {
    Success,
    InvalidSubId,
    InvalidAddress,
    InvalidValue,
    ConnectFail,
    TooManyDevices,
    AlreadyExists,
    Busy,
    UnknownDevice,
    ResourceError,
    RequestUnavailable,
    InvalidParamValue,
    WrongPinCode,
    Other(u8),
}

impl From<u8> for Hidpp10ErrorCode {
    fn from(code: u8) -> Self {
        use Hidpp10ErrorCode::*;
        match code {
            0x00 => Success,
            0x01 => InvalidSubId,
            0x02 => InvalidAddress,
            0x03 => InvalidValue,
            0x04 => ConnectFail,
            0x05 => TooManyDevices,
            0x06 => AlreadyExists,
            0x07 => Busy,
            0x08 => UnknownDevice,
            0x09 => ResourceError,
            0x0A => RequestUnavailable,
            0x0B => InvalidParamValue,
            0x0C => WrongPinCode,
            other => Other(other),
        }
    }
}

/// Everything that can go wrong with a HID++ request.
#[derive(Debug)]
pub enum Error {
    /// Reading or writing the hidraw node failed.
    Io(io::Error),
    /// The device did not answer in time. Usually it is asleep or switched
    /// to another host.
    Timeout,
    /// A report could not be built or parsed.
    Frame(FrameError),
    /// The device answered with a HID++ 2.0 error.
    Hidpp20(Hidpp20ErrorCode),
    /// The device or receiver answered with a HID++ 1.0 error.
    Hidpp10(Hidpp10ErrorCode),
    /// The device does not have the feature this call needs.
    FeatureNotSupported(u16),
    /// The mouse says this control cannot be diverted, so it cannot be
    /// remapped. Nothing was sent.
    NotDivertable(u16),
    /// HeyMouse refused a value before sending it, because the mouse said it
    /// doesn't support it. Nothing was sent.
    Refused(&'static str),
    /// The reply was shorter or stranger than the protocol allows.
    UnexpectedReply(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "I/O error: {e}"),
            Error::Timeout => write!(f, "the device did not answer in time"),
            Error::Frame(e) => write!(f, "bad report: {e}"),
            Error::Hidpp20(code) => write!(f, "HID++ 2.0 error: {code:?}"),
            Error::Hidpp10(code) => write!(f, "HID++ 1.0 error: {code:?}"),
            Error::FeatureNotSupported(id) => write!(f, "feature {id:#06x} is not supported"),
            Error::NotDivertable(cid) => write!(f, "control {cid:#06x} cannot be remapped"),
            Error::Refused(why) => write!(f, "not sent: {why}"),
            Error::UnexpectedReply(why) => write!(f, "unexpected reply: {why}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            Error::Frame(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<FrameError> for Error {
    fn from(e: FrameError) -> Self {
        Error::Frame(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_map_both_ways() {
        assert_eq!(Hidpp20ErrorCode::from(0x09), Hidpp20ErrorCode::Unsupported);
        assert_eq!(Hidpp20ErrorCode::from(0x42), Hidpp20ErrorCode::Other(0x42));
        assert_eq!(Hidpp10ErrorCode::from(0x01), Hidpp10ErrorCode::InvalidSubId);
        assert_eq!(Hidpp10ErrorCode::from(0x0C), Hidpp10ErrorCode::WrongPinCode);
    }
}
