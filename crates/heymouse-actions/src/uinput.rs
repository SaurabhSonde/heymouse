//! The real output: a virtual keyboard and mouse through `/dev/uinput`.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};

use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, BusType, InputEvent, InputId, KeyCode, RelativeAxisCode};

use crate::keys::{btn, rel, Key};
use crate::output::{InputSink, RawEvent};

/// The name the virtual device shows in `libinput list-devices`.
pub const DEVICE_NAME: &str = "HeyMouse virtual input";

/// `BUS_VIRTUAL` from `linux/input.h`.
const BUS_VIRTUAL: u16 = 0x06;

/// A virtual keyboard and mouse.
///
/// Opening `/dev/uinput` needs permission: the packages add a udev rule for
/// this. Until then, `sudo` works for a quick try.
///
/// When this is dropped the kernel removes the device, and every key it was
/// holding is released with it, so a crash can't leave a key stuck.
///
/// Opening one also stops terminal job control from pausing this process
/// (see [`keep_running_when_paused`]). A paused process can't lift the keys
/// it holds, and they stay down until it ends.
pub struct UinputSink {
    device: VirtualDevice,
}

impl UinputSink {
    pub fn new() -> io::Result<Self> {
        if !keep_running_when_paused() {
            return Err(io::Error::other(
                "could not stop Ctrl+Z from pausing HeyMouse, so keys could get stuck",
            ));
        }
        let mut keys = AttributeSet::<KeyCode>::new();
        for k in Key::all() {
            keys.insert(KeyCode::new(k.0));
        }
        for b in [btn::LEFT, btn::RIGHT, btn::MIDDLE, btn::SIDE, btn::EXTRA] {
            keys.insert(KeyCode::new(b));
        }
        let mut axes = AttributeSet::<RelativeAxisCode>::new();
        // X and Y make desktops treat the device as a mouse, which they need
        // to accept its buttons. HeyMouse never moves the pointer with them.
        for a in [
            0x00, // REL_X
            0x01, // REL_Y
            rel::WHEEL,
            rel::HWHEEL,
            rel::WHEEL_HI_RES,
            rel::HWHEEL_HI_RES,
        ] {
            axes.insert(RelativeAxisCode(a));
        }
        let device = VirtualDevice::builder()?
            .name(DEVICE_NAME)
            .input_id(InputId::new(BusType(BUS_VIRTUAL), 0, 0, 1))
            .with_keys(&keys)?
            .with_relative_axes(&axes)?
            .build()?;
        Ok(UinputSink { device })
    }
}

impl InputSink for UinputSink {
    fn send(&mut self, frame: &[RawEvent]) -> io::Result<()> {
        let events: Vec<InputEvent> = frame
            .iter()
            .map(|e| InputEvent::new(e.kind.type_code(), e.code, e.value))
            .collect();
        // `emit` ends the frame with SYN_REPORT.
        self.device.emit(&events)
    }
}

/// Stops Ctrl+Z from pausing this process. Returns whether that worked.
///
/// A process that holds keys down through a virtual device must keep
/// running, or it can't let go of them. This happened for real: a mouse
/// button mapped to `Ctrl+Z` pressed Ctrl+Z in the terminal that was running
/// HeyMouse, the terminal paused HeyMouse with Ctrl still held, and from then
/// on every key typed anywhere arrived as Ctrl plus that key. The keyboard
/// only came back when the paused process was ended.
///
/// Ctrl+Z sends `SIGTSTP`, which pauses a process unless it handles the
/// signal. This installs a handler that only notes the signal arrived, so the
/// process carries on. Calling it again does nothing more. Ctrl+C, closing
/// the terminal and `kill` still end the process normally, and `SIGSTOP`,
/// which can't be handled, is never sent by a key press.
pub fn keep_running_when_paused() -> bool {
    static INSTALLED: OnceLock<bool> = OnceLock::new();
    *INSTALLED.get_or_init(|| {
        signal_hook::flag::register(signal_hook::consts::SIGTSTP, Arc::clone(&CTRL_Z_SEEN)).is_ok()
    })
}

/// Set once a Ctrl+Z has been caught and ignored.
static CTRL_Z_SEEN: LazyLock<Arc<AtomicBool>> = LazyLock::new(|| Arc::new(AtomicBool::new(false)));

/// Whether a Ctrl+Z reached this process and was ignored.
pub fn ctrl_z_was_ignored() -> bool {
    CTRL_Z_SEEN.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::{ctrl_z_was_ignored, keep_running_when_paused};

    #[test]
    fn ctrl_z_no_longer_pauses_the_process() {
        assert!(keep_running_when_paused());
        // Without the line above this would pause the test run forever.
        signal_hook::low_level::raise(signal_hook::consts::SIGTSTP).unwrap();
        assert!(ctrl_z_was_ignored());
    }
}
