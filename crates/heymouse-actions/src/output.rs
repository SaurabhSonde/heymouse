//! Where pressed keys and clicks go.

use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// A key or mouse button. Value 1 is down, 0 is up.
    Key,
    /// Relative movement or wheel.
    Rel,
}

impl EventKind {
    /// The kernel's `EV_*` type number.
    pub fn type_code(self) -> u16 {
        match self {
            EventKind::Key => 0x01,
            EventKind::Rel => 0x02,
        }
    }
}

/// One Linux input event, without the timestamp the kernel adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawEvent {
    pub kind: EventKind,
    pub code: u16,
    pub value: i32,
}

impl RawEvent {
    pub fn key(code: u16, down: bool) -> Self {
        RawEvent {
            kind: EventKind::Key,
            code,
            value: i32::from(down),
        }
    }

    pub fn rel(code: u16, value: i32) -> Self {
        RawEvent {
            kind: EventKind::Rel,
            code,
            value,
        }
    }
}

/// Something that takes input events. Each call is one frame: the events in
/// it happen at the same moment and are followed by a sync report.
pub trait InputSink {
    fn send(&mut self, frame: &[RawEvent]) -> io::Result<()>;
}

impl<T: InputSink + ?Sized> InputSink for &mut T {
    fn send(&mut self, frame: &[RawEvent]) -> io::Result<()> {
        (**self).send(frame)
    }
}

/// Keeps every frame it is given. Used in tests and for dry runs.
#[derive(Debug, Default)]
pub struct RecordingSink {
    pub frames: Vec<Vec<RawEvent>>,
    /// When set, every send after this many frames fails, to test how the
    /// runner copes with a sink that stops working.
    pub fail_after: Option<usize>,
}

impl InputSink for RecordingSink {
    fn send(&mut self, frame: &[RawEvent]) -> io::Result<()> {
        if self.fail_after.is_some_and(|n| self.frames.len() >= n) {
            return Err(io::Error::other("recording sink set to fail"));
        }
        self.frames.push(frame.to_vec());
        Ok(())
    }
}
