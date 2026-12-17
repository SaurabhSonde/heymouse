//! The byte pipe a [`Device`](crate::Device) talks through.
//!
//! In the service this is a hidraw node. In tests it is [`MockTransport`],
//! which checks every write against a script and plays back recorded replies.

use std::collections::VecDeque;
use std::io;
use std::time::Duration;

/// A bidirectional HID report pipe.
pub trait Transport {
    /// Writes one output report, report ID included.
    fn write(&mut self, report: &[u8]) -> io::Result<()>;

    /// Waits up to `timeout` for one input report and copies it into `buf`.
    /// Returns the number of bytes read, or `Ok(0)` if nothing arrived.
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize>;
}

impl<T: Transport + ?Sized> Transport for &mut T {
    fn write(&mut self, report: &[u8]) -> io::Result<()> {
        (**self).write(report)
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        (**self).read(buf, timeout)
    }
}

/// One expected write and the reports the fake device sends back for it.
#[derive(Debug, Clone)]
pub struct Exchange {
    pub expect: Vec<u8>,
    pub replies: Vec<Vec<u8>>,
}

/// A scripted fake device for tests.
///
/// Every write must match the next [`Exchange`] in the script byte for byte,
/// or the write fails. This is how tests prove the code never sends anything
/// it shouldn't.
#[derive(Debug, Default)]
pub struct MockTransport {
    script: VecDeque<Exchange>,
    inbox: VecDeque<Vec<u8>>,
    written: Vec<Vec<u8>>,
}

impl MockTransport {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an expected write and its replies to the script.
    pub fn expect(mut self, write: &[u8], replies: &[&[u8]]) -> Self {
        self.script.push_back(Exchange {
            expect: pad(write),
            replies: replies.iter().map(|r| pad(r)).collect(),
        });
        self
    }

    /// Queues a report the device sends on its own (an event).
    pub fn push_event(&mut self, report: &[u8]) {
        self.inbox.push_back(pad(report));
    }

    /// Every report written so far.
    pub fn written(&self) -> &[Vec<u8>] {
        &self.written
    }

    /// True once every scripted exchange has happened.
    pub fn is_done(&self) -> bool {
        self.script.is_empty()
    }
}

/// Pads a report to its full length so test scripts can leave out trailing
/// zeros.
fn pad(report: &[u8]) -> Vec<u8> {
    let len = match report.first() {
        Some(0x10) => 7,
        Some(0x11) => 20,
        Some(0x12) => 64,
        _ => report.len(),
    };
    let mut v = report.to_vec();
    if v.len() < len {
        v.resize(len, 0);
    }
    v
}

impl Transport for MockTransport {
    fn write(&mut self, report: &[u8]) -> io::Result<()> {
        self.written.push(report.to_vec());
        let Some(next) = self.script.pop_front() else {
            return Err(io::Error::other(format!(
                "unexpected write {report:02x?}: script is finished"
            )));
        };
        if next.expect != report {
            return Err(io::Error::other(format!(
                "unexpected write {report:02x?}, expected {:02x?}",
                next.expect
            )));
        }
        self.inbox.extend(next.replies);
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8], _timeout: Duration) -> io::Result<usize> {
        match self.inbox.pop_front() {
            Some(r) => {
                let n = r.len().min(buf.len());
                buf[..n].copy_from_slice(&r[..n]);
                Ok(n)
            }
            None => Ok(0),
        }
    }
}
