//! The settings and wheel code against a simulated MX Master 4.
//!
//! [`SimMouse`] answers HID++ the way the real mouse does for the features
//! the wheels use (root, high-resolution wheel, thumb wheel) and reports
//! the rest as missing. It also plays the kernel: a wheel that isn't
//! diverted scrolls on its own, so every test can check that a turn
//! scrolls exactly once, by the kernel or by HeyMouse, and never both or
//! neither.
//!
//! What the simulation can't prove is the real mouse's own behaviour (the
//! counts per notch, the thumb wheel's sign); those are taken from the
//! HID++ documents and need one check on real hardware.

use std::collections::VecDeque;
use std::io;
use std::time::Duration;

use heymouse_actions::{EventKind, RecordingSink, Runner};
use heymouse_config::Config;
use hidpp::{Device, Report, Transport};

use crate::apply::apply;
use crate::wheels::SlotWheels;

const IDX_WHEEL: u8 = 0x0C;
const IDX_THUMB: u8 = 0x0E;
const INVERT: u8 = 1 << 2;
const HIGH_RES: u8 = 1 << 1;
const DIVERTED: u8 = 1 << 0;

struct SimMouse {
    /// High-resolution counts per notch.
    multiplier: u8,
    /// The wheel mode: invert, resolution, target bits.
    wheel_mode: u8,
    thumb_diverted: bool,
    thumb_inverted: bool,
    /// Thumb wheel: notches per turn scrolling normally, counts per turn
    /// diverted, and whether positive rotation is right.
    thumb_native: u16,
    thumb_diverted_res: u16,
    thumb_positive_right: bool,
    inbox: VecDeque<Vec<u8>>,
}

impl SimMouse {
    /// As the mouse is after the kernel driver set it up: high resolution,
    /// scrolling normally.
    fn new() -> Self {
        SimMouse {
            multiplier: 8,
            wheel_mode: HIGH_RES,
            thumb_diverted: false,
            thumb_inverted: false,
            thumb_native: 18,
            thumb_diverted_res: 120,
            thumb_positive_right: true,
            inbox: VecDeque::new(),
        }
    }

    /// The mouse slept or reconnected: diverted wheels go back to normal,
    /// and the kernel sets its resolution again.
    fn reconnect(&mut self) {
        self.wheel_mode = HIGH_RES;
        self.thumb_diverted = false;
    }

    fn reply(&mut self, req: &[u8], params: &[u8]) {
        let mut r = vec![0x11, req[1], req[2], req[3]];
        r.extend_from_slice(params);
        r.resize(20, 0);
        self.inbox.push_back(r);
    }

    /// Turns the main wheel by `counts` high-resolution counts (8 a notch),
    /// away from you positive. Returns what the kernel scrolled (high
    /// resolution units, up positive) and the HID++ event HeyMouse gets,
    /// one or the other.
    fn turn_wheel(&self, counts: i16) -> (i32, Option<Report>) {
        if self.wheel_mode & DIVERTED != 0 {
            let [hi, lo] = counts.to_be_bytes();
            let mut b = vec![0x11, 0xFF, IDX_WHEEL, 0x00, 0x10 | 1, hi, lo];
            b.resize(20, 0);
            return (0, Some(Report::parse(&b).unwrap()));
        }
        let sign = if self.wheel_mode & INVERT != 0 { -1 } else { 1 };
        (
            sign * i32::from(counts) * 120 / i32::from(self.multiplier),
            None,
        )
    }

    /// Rolls the thumb wheel by `counts` (diverted resolution), positive
    /// toward the front. Returns the kernel's sideways scroll (right
    /// positive) or HeyMouse's event.
    fn roll_thumb(&self, counts: i16) -> (i32, Option<Report>) {
        if self.thumb_diverted {
            let [hi, lo] = counts.to_be_bytes();
            let mut b = vec![0x11, 0xFF, IDX_THUMB, 0x00, hi, lo, 0, 0, 2, 0];
            b.resize(20, 0);
            return (0, Some(Report::parse(&b).unwrap()));
        }
        let mut sign = if self.thumb_positive_right { 1 } else { -1 };
        if self.thumb_inverted {
            sign = -sign;
        }
        let units = i32::from(counts) * 120 * i32::from(self.thumb_native)
            / i32::from(self.thumb_diverted_res);
        (sign * units, None)
    }
}

impl Transport for SimMouse {
    fn write(&mut self, req: &[u8]) -> io::Result<()> {
        let (fi, func, p) = (req[2], req[3] >> 4, &req[4..]);
        match (fi, func) {
            // Root getFeature: only the two wheels.
            (0x00, 0) => {
                let id = u16::from_be_bytes([p[0], p[1]]);
                let index = match id {
                    0x2121 => IDX_WHEEL,
                    0x2150 => IDX_THUMB,
                    _ => 0,
                };
                self.reply(req, &[index, 0, 0]);
            }
            (IDX_WHEEL, 0) => {
                let m = self.multiplier;
                // Can invert (bit 3) and has a ratchet switch (bit 2).
                self.reply(req, &[m, 0x0C, 24, 0]);
            }
            (IDX_WHEEL, 1) => {
                let m = self.wheel_mode;
                self.reply(req, &[m]);
            }
            (IDX_WHEEL, 2) => {
                self.wheel_mode = p[0] & 0x07;
                let m = self.wheel_mode;
                self.reply(req, &[m]);
            }
            (IDX_THUMB, 0) => {
                let [nh, nl] = self.thumb_native.to_be_bytes();
                let [dh, dl] = self.thumb_diverted_res.to_be_bytes();
                let dir = u8::from(self.thumb_positive_right);
                self.reply(req, &[nh, nl, dh, dl, dir, 0x0E, 0, 1]);
            }
            (IDX_THUMB, 1) => {
                let (d, i) = (u8::from(self.thumb_diverted), u8::from(self.thumb_inverted));
                self.reply(req, &[d, i]);
            }
            (IDX_THUMB, 2) => {
                self.thumb_diverted = p[0] == 1;
                self.thumb_inverted = p[1] & 1 != 0;
                self.reply(req, &[]);
            }
            _ => {
                return Err(io::Error::other(format!(
                    "the simulated mouse got {req:02x?}"
                )))
            }
        }
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8], _timeout: Duration) -> io::Result<usize> {
        match self.inbox.pop_front() {
            Some(r) => {
                buf[..r.len()].copy_from_slice(&r);
                Ok(r.len())
            }
            None => Ok(0),
        }
    }
}

/// What the service does when a mouse appears or the settings change:
/// send the settings, then divert or give back each wheel.
fn settle(sim: &mut SimMouse, wheels: &mut SlotWheels, cfg: &Config) {
    let mut dev = Device::new(&mut *sim, 0xFF);
    let _ = apply(&mut dev, cfg);
    let _ = wheels.sync(&mut dev, cfg, true);
}

/// High-resolution units HeyMouse scrolled on `axis`, and the classic
/// notches, from what the runner sent.
fn sent(runner: &Runner<RecordingSink>, hi_res: u16, notch: u16) -> (i32, i32) {
    let mut out = (0, 0);
    for e in runner.sink().frames.iter().flatten() {
        assert_eq!(e.kind, EventKind::Rel);
        if e.code == hi_res {
            out.0 += e.value;
        } else if e.code == notch {
            out.1 += e.value;
        }
    }
    out
}

/// Turns the main wheel `notches` notches up, one count at a time, and
/// returns (kernel units, HeyMouse units, HeyMouse classic notches).
fn scroll(sim: &mut SimMouse, wheels: &mut SlotWheels, notches: i16) -> (i32, i32, i32) {
    let mut runner = Runner::new(RecordingSink::default());
    let mut kernel = 0;
    let step = notches.signum();
    for _ in 0..(notches.abs() * 8) {
        let (k, event) = sim.turn_wheel(step);
        kernel += k;
        if let Some(r) = event {
            assert!(
                wheels.report(&r, Some(&mut runner)).is_some(),
                "a diverted turn went unhandled"
            );
        }
    }
    let (hi, n) = sent(&runner, 0x0B, 0x08);
    (kernel, hi, n)
}

fn roll(sim: &mut SimMouse, wheels: &mut SlotWheels, counts: i16) -> (i32, i32) {
    let mut runner = Runner::new(RecordingSink::default());
    let mut kernel = 0;
    for _ in 0..counts.abs() {
        let (k, event) = sim.roll_thumb(counts.signum());
        kernel += k;
        if let Some(r) = event {
            assert!(wheels.report(&r, Some(&mut runner)).is_some());
        }
    }
    (kernel, sent(&runner, 0x0C, 0x06).0)
}

fn cfg(speed: u8, smooth: bool) -> Config {
    let mut c = Config::default();
    c.scroll.speed = speed;
    c.scroll.smooth = smooth;
    c
}

#[test]
fn default_settings_leave_both_wheels_to_the_kernel() {
    let mut sim = SimMouse::new();
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &Config::default());
    assert!(!w.any());
    assert_eq!(sim.wheel_mode, HIGH_RES);
    assert!(!sim.thumb_diverted);
    // Ten notches up: 1200 units, all from the kernel.
    assert_eq!(scroll(&mut sim, &mut w, 10), (1200, 0, 0));
}

#[test]
fn scroll_speed_20_60_100() {
    // At 20, about half as far: 0.25 + 0.75 * 19 / 59 of the kernel's 1200.
    for (speed, want) in [(20, 589), (60, 1200), (100, 3600)] {
        let mut sim = SimMouse::new();
        let mut w = SlotWheels::default();
        settle(&mut sim, &mut w, &cfg(speed, true));
        let (kernel, hi, notches) = scroll(&mut sim, &mut w, 10);
        if speed == 60 {
            assert_eq!((kernel, hi), (want, 0), "speed 60 is the kernel's");
        } else {
            assert_eq!(kernel, 0, "speed {speed}: the kernel scrolled too");
            // Within one unit of rounding.
            assert!(
                (hi - want).abs() <= 1,
                "speed {speed}: {hi} units, want {want}"
            );
            assert_eq!(notches, hi / 120, "speed {speed}: classic notches");
        }
    }
}

#[test]
fn smooth_off_sends_whole_notches_only() {
    let mut sim = SimMouse::new();
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &cfg(60, false));
    assert!(w.any(), "line by line differs from the kernel's fine steps");
    let mut runner = Runner::new(RecordingSink::default());
    for _ in 0..24 {
        let (_, event) = sim.turn_wheel(1);
        w.report(&event.unwrap(), Some(&mut runner));
    }
    let frames = &runner.sink().frames;
    assert_eq!(frames.len(), 3, "one frame a notch");
    for f in frames {
        assert_eq!(f[0].value, 120);
        assert_eq!(f[1].value, 1);
    }
}

#[test]
fn smooth_on_sends_fine_steps() {
    let mut sim = SimMouse::new();
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &cfg(80, true));
    let mut runner = Runner::new(RecordingSink::default());
    let (_, event) = sim.turn_wheel(1);
    w.report(&event.unwrap(), Some(&mut runner));
    let f = &runner.sink().frames;
    assert_eq!(f.len(), 1);
    assert!(f[0][0].value > 0 && f[0][0].value < 120, "{:?}", f[0]);
}

#[test]
fn natural_direction_holds_when_diverted() {
    let mut c = cfg(60, true);
    c.scroll.natural = true;
    let mut sim = SimMouse::new();
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &c);
    let (kernel, _, _) = scroll(&mut sim, &mut w, 2);
    assert_eq!(kernel, -240, "natural at the kernel's own speed");

    c.scroll.speed = 80;
    settle(&mut sim, &mut w, &c);
    assert_eq!(
        sim.wheel_mode,
        DIVERTED | HIGH_RES,
        "the mouse's own inversion is off while diverted"
    );
    let (kernel, hi, _) = scroll(&mut sim, &mut w, 2);
    assert_eq!(kernel, 0);
    assert!(hi < 0, "natural still scrolls down for an up turn: {hi}");
}

#[test]
fn changing_back_gives_the_wheel_back_as_the_kernel_set_it() {
    let mut sim = SimMouse::new();
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &cfg(100, true));
    assert_eq!(sim.wheel_mode, DIVERTED | HIGH_RES);
    settle(&mut sim, &mut w, &cfg(60, true));
    assert_eq!(sim.wheel_mode, HIGH_RES);
    assert!(!w.any());
    assert_eq!(scroll(&mut sim, &mut w, 1), (120, 0, 0));
}

#[test]
fn thumb_wheel_20_50_100_keeps_its_direction() {
    let native = {
        let mut sim = SimMouse::new();
        let mut w = SlotWheels::default();
        settle(&mut sim, &mut w, &Config::default());
        roll(&mut sim, &mut w, 120)
    };
    assert_eq!(
        native,
        (18 * 120, 0),
        "one full turn at 50 is the kernel's 18 notches"
    );
    for (speed, factor) in [(20, 0.25 + 0.75 * 19.0 / 49.0), (100, 3.0)] {
        let mut c = Config::default();
        c.thumb_wheel.speed = speed;
        let mut sim = SimMouse::new();
        let mut w = SlotWheels::default();
        settle(&mut sim, &mut w, &c);
        assert!(sim.thumb_diverted);
        let (kernel, hi) = roll(&mut sim, &mut w, 120);
        assert_eq!(kernel, 0);
        let want = f64::from(native.0) * factor;
        assert!(
            (f64::from(hi) - want).abs() <= 1.0,
            "speed {speed}: {hi}, want {want}"
        );
        assert!(
            hi.signum() == native.0.signum(),
            "speed {speed} turned the direction round"
        );
    }
}

#[test]
fn thumb_wheel_inverted_stays_inverted_when_diverted() {
    let mut c = Config::default();
    c.thumb_wheel.inverted = true;
    let mut sim = SimMouse::new();
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &c);
    let native = roll(&mut sim, &mut w, 60).0;
    assert!(native < 0);
    c.thumb_wheel.speed = 80;
    settle(&mut sim, &mut w, &c);
    assert!(
        !sim.thumb_inverted,
        "the mouse's own inversion is off while diverted"
    );
    assert!(roll(&mut sim, &mut w, 60).1 < 0);
}

#[test]
fn a_clean_stop_gives_both_wheels_back() {
    let mut c = cfg(100, false);
    c.thumb_wheel.speed = 100;
    c.scroll.natural = true;
    let mut sim = SimMouse::new();
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &c);
    assert!(sim.wheel_mode & DIVERTED != 0 && sim.thumb_diverted);
    let mut dev = Device::new(&mut sim, 0xFF);
    assert!(w.give_back(&mut dev, &c).is_empty());
    drop(dev);
    assert_eq!(
        sim.wheel_mode,
        HIGH_RES | INVERT,
        "the kernel's resolution, with natural direction"
    );
    assert!(!sim.thumb_diverted);
    assert_eq!(scroll(&mut sim, &mut w, 1).0, -120);
    assert!(roll(&mut sim, &mut w, 10).0 != 0);
}

#[test]
fn a_crash_and_restart_picks_the_wheels_up_again() {
    let c = cfg(100, true);
    let mut sim = SimMouse::new();
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &c);
    // The service dies without giving the wheel back.
    let _ = w; // the service dies without giving the wheel back
    assert!(sim.wheel_mode & DIVERTED != 0);
    // systemd starts it again: it finds the wheel still diverted, takes it
    // over and scrolls as before.
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &c);
    let (kernel, hi, _) = scroll(&mut sim, &mut w, 1);
    assert_eq!((kernel, hi), (0, 360));
    // And speed 60 then hands it back to the kernel in high resolution.
    settle(&mut sim, &mut w, &cfg(60, true));
    assert_eq!(sim.wheel_mode, HIGH_RES);
}

#[test]
fn a_crash_with_no_restart_ends_when_the_mouse_sleeps() {
    let mut sim = SimMouse::new();
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &cfg(100, true));
    let _ = w; // the service dies without giving the wheel back
    sim.reconnect();
    let mut w = SlotWheels::default();
    assert_eq!(scroll(&mut sim, &mut w, 1), (120, 0, 0));
}

#[test]
fn a_reconnect_is_diverted_again() {
    let c = cfg(100, true);
    let mut sim = SimMouse::new();
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &c);
    sim.reconnect();
    // The service sees the mouse come back and treats it as fresh.
    w.forget();
    settle(&mut sim, &mut w, &c);
    assert_eq!(scroll(&mut sim, &mut w, 1), (0, 360, 3));
}

#[test]
fn no_virtual_mouse_means_nothing_is_diverted() {
    let mut sim = SimMouse::new();
    let mut w = SlotWheels::default();
    let c = cfg(100, false);
    let mut dev = Device::new(&mut sim, 0xFF);
    let _ = apply(&mut dev, &c);
    let _ = w.sync(&mut dev, &c, false);
    drop(dev);
    assert!(!w.any());
    assert_eq!(scroll(&mut sim, &mut w, 1), (120, 0, 0));
}

#[test]
fn a_mouse_without_hires_scrolling_from_the_kernel() {
    // With a kernel that doesn't know the mouse, it scrolls a notch at a
    // time. Smooth on (the default) then needs HeyMouse.
    let mut sim = SimMouse::new();
    sim.wheel_mode = 0;
    let mut w = SlotWheels::default();
    settle(&mut sim, &mut w, &Config::default());
    assert!(w.any());
    let (kernel, hi, notches) = scroll(&mut sim, &mut w, 2);
    assert_eq!((kernel, hi, notches), (0, 240, 2));
    // Giving it back restores low resolution, so the kernel's scaling
    // stays right.
    let mut dev = Device::new(&mut sim, 0xFF);
    w.give_back(&mut dev, &Config::default());
    drop(dev);
    assert_eq!(sim.wheel_mode, 0);
}
