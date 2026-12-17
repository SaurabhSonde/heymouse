//! The real output: a virtual keyboard and mouse through `/dev/uinput`.

use std::io;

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
pub struct UinputSink {
    device: VirtualDevice,
}

impl UinputSink {
    pub fn new() -> io::Result<Self> {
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
