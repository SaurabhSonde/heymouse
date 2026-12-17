//! A [`Transport`] over a Linux `/dev/hidrawN` node.
//!
//! Reads and writes whole reports; `read` waits with `poll(2)` so a sleeping
//! mouse turns into a timeout instead of a hang.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::event::{poll, PollFd, PollFlags, Timespec};

use crate::transport::Transport;

/// An open hidraw node.
#[derive(Debug)]
pub struct Hidraw {
    file: File,
    path: PathBuf,
}

impl Hidraw {
    /// Opens a hidraw node for reading and writing. Needs read and write
    /// permission on the node: the udev rule the packages install grants
    /// it to the logged-in user. During development, `sudo` works.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let file = OpenOptions::new().read(true).write(true).open(&path)?;
        Ok(Hidraw { file, path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Transport for Hidraw {
    fn write(&mut self, report: &[u8]) -> io::Result<()> {
        let n = self.file.write(report)?;
        if n != report.len() {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                format!(
                    "short write to {}: {n} of {}",
                    self.path.display(),
                    report.len()
                ),
            ));
        }
        Ok(())
    }

    /// Waits up to `timeout` for one report. A signal arriving meanwhile
    /// (Ctrl+C, a window resize, an ignored Ctrl+Z) doesn't end the wait
    /// early with an error: the wait carries on for the time that is left,
    /// and callers check their own stop flags between reads.
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let ts = Timespec {
                tv_sec: left.as_secs().try_into().unwrap_or(i64::MAX),
                tv_nsec: left.subsec_nanos().into(),
            };
            let fd = self.file.as_fd();
            let mut fds = [PollFd::new(&fd, PollFlags::IN)];
            let ready = match poll(&mut fds, Some(&ts)) {
                Ok(n) => n,
                Err(rustix::io::Errno::INTR) => {
                    if left.is_zero() {
                        return Ok(0);
                    }
                    continue;
                }
                Err(e) => return Err(io::Error::from(e)),
            };
            if ready == 0 {
                return Ok(0);
            }
            let revents = fds[0].revents();
            if revents.intersects(PollFlags::HUP | PollFlags::ERR)
                && !revents.contains(PollFlags::IN)
            {
                return Err(io::Error::new(
                    io::ErrorKind::NotConnected,
                    format!("{} was unplugged", self.path.display()),
                ));
            }
            match self.file.read(buf) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                other => return other,
            }
        }
    }
}
