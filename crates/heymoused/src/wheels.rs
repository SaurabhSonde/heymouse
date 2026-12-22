//! Scroll speed and smooth scrolling for the main wheel, and the thumb
//! wheel's speed.
//!
//! A mouse can't change how far its wheels scroll. So when the settings ask
//! for a speed or a smoothness the wheel doesn't have on its own, the
//! service diverts that wheel: its movement comes here over HID++ instead
//! of going to the kernel, and the service scrolls through its virtual
//! mouse, scaled. At the wheel's own speed and smoothness nothing is
//! diverted, and the kernel scrolls exactly as it does without HeyMouse.
//!
//! A diverted wheel only scrolls while the service runs. On a clean stop the
//! service gives it back; if the service is killed, the mouse gives it back
//! itself the next time it sleeps or reconnects, and the service diverts it
//! again when it starts.

use heymouse_actions::{InputSink, Runner};
use heymouse_config::Config;
use hidpp::feature_ids::{HIRES_WHEEL, THUMB_WHEEL};
use hidpp::features::hires_wheel::{WheelMovement, WheelState};
use hidpp::features::thumb_wheel::ThumbWheelEvent;
use hidpp::{Device, Error, Report, Transport};

/// High-resolution units in one notch, as the kernel counts them.
const PER_NOTCH: f64 = 120.0;

/// The scroll speed that is the wheel's own: the settings file's default.
pub const SCROLL_NATIVE: u8 = 60;
/// The thumb wheel speed that is its own: the settings file's default.
pub const THUMB_NATIVE: u8 = 50;

/// How much faster than its own speed a wheel scrolls at `speed` (1 to
/// 100), where `native` is the wheel's own speed. From a quarter at 1, up
/// to the same at `native`, to three times at 100.
pub fn speed_factor(speed: u8, native: u8) -> f64 {
    let s = f64::from(speed.clamp(1, 100));
    let n = f64::from(native.clamp(2, 99));
    if s <= n {
        0.25 + 0.75 * (s - 1.0) / (n - 1.0)
    } else {
        1.0 + 2.0 * (s - n) / (100.0 - n)
    }
}

/// Turns wheel counts into scroll amounts.
#[derive(Debug, Clone, PartialEq)]
struct Scaler {
    /// High-resolution units per count, with the speed and direction in.
    per_count: f64,
    /// Fine scrolling (true), or whole notches only.
    smooth: bool,
    /// Units not sent yet: the fraction left over, or in notch mode
    /// everything short of a whole notch.
    left: f64,
    /// Units sent since the last whole notch, for the classic wheel axis.
    since_notch: i32,
}

impl Scaler {
    fn new(per_count: f64, smooth: bool) -> Self {
        Scaler {
            per_count,
            smooth,
            left: 0.0,
            since_notch: 0,
        }
    }

    /// Takes `counts` of movement and returns the high-resolution units
    /// and whole notches to scroll now, or `None` when it adds up to
    /// nothing yet.
    fn feed(&mut self, counts: i32) -> Option<(i32, i32)> {
        let units = f64::from(counts) * self.per_count;
        // Turning back starts afresh, so the first notch the other way
        // always scrolls.
        if units * self.left < 0.0 {
            self.left = 0.0;
        }
        if units * f64::from(self.since_notch) < 0.0 {
            self.since_notch = 0;
        }
        self.left += units;
        if self.smooth {
            let now = self.left.trunc() as i32;
            if now == 0 {
                return None;
            }
            self.left -= f64::from(now);
            self.since_notch += now;
            let notches = self.since_notch / PER_NOTCH as i32;
            self.since_notch -= notches * PER_NOTCH as i32;
            Some((now, notches))
        } else {
            let notches = (self.left / PER_NOTCH).trunc() as i32;
            if notches == 0 {
                return None;
            }
            self.left -= f64::from(notches) * PER_NOTCH;
            Some((notches * PER_NOTCH as i32, notches))
        }
    }
}

/// The main wheel while it is diverted.
#[derive(Debug)]
struct Main {
    index: u8,
    /// Its mode before it was diverted, to give it back as it was.
    before: WheelState,
    /// High-resolution counts per notch.
    multiplier: u8,
    scaler: Scaler,
}

/// The thumb wheel while it is diverted.
#[derive(Debug)]
struct Thumb {
    index: u8,
    scaler: Scaler,
}

/// The wheels of one mouse.
#[derive(Debug, Default)]
pub struct SlotWheels {
    main: Option<Main>,
    thumb: Option<Thumb>,
}

/// Which wheel a report turned, for lighting it up in the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turned {
    Main,
    Thumb,
}

fn not_on_mouse(e: &Error) -> bool {
    matches!(e, Error::FeatureNotSupported(_))
}

impl SlotWheels {
    /// Diverts each wheel whose settings it can't do on its own, and gives
    /// back the others. `can_scroll` is false when the service has no
    /// virtual mouse to scroll with: then nothing is diverted. Returns what
    /// changed, for the log.
    pub fn sync<T: Transport>(
        &mut self,
        dev: &mut Device<T>,
        cfg: &Config,
        can_scroll: bool,
    ) -> Vec<String> {
        let mut log = Vec::new();
        if let Err(e) = self.sync_main(dev, cfg, can_scroll, &mut log) {
            if !not_on_mouse(&e) {
                log.push(format!("scroll speed failed: {e}"));
            }
        }
        if let Err(e) = self.sync_thumb(dev, cfg, can_scroll, &mut log) {
            if !not_on_mouse(&e) {
                log.push(format!("thumb wheel speed failed: {e}"));
            }
        }
        log
    }

    fn sync_main<T: Transport>(
        &mut self,
        dev: &mut Device<T>,
        cfg: &Config,
        can_scroll: bool,
        log: &mut Vec<String>,
    ) -> Result<(), Error> {
        let speed = cfg.scroll.speed;
        let smooth = cfg.scroll.smooth;
        // Whether the wheel scrolls finely on its own: the kernel driver
        // turns on high resolution where it knows how to scale it.
        let own_smooth = match &self.main {
            Some(m) => m.before.high_resolution,
            None => dev.wheel_state()?.high_resolution,
        };
        let want = can_scroll && (speed != SCROLL_NATIVE || smooth != own_smooth);
        if !want {
            if let Some(m) = self.main.take() {
                dev.restore_wheel(m.before, cfg.scroll.natural)?;
                log.push("scroll wheel scrolls on its own again".into());
            }
            return Ok(());
        }
        let multiplier = dev.wheel_capabilities()?.multiplier.max(1);
        // Diverting again is harmless, and undoes the direction change the
        // other settings may have just sent.
        let before = dev.divert_wheel()?;
        let index = dev
            .known_features()
            .get(&HIRES_WHEEL)
            .map(|f| f.index)
            .ok_or(Error::FeatureNotSupported(HIRES_WHEEL))?;
        // Away from you is up; natural scrolling turns it round. The mouse
        // doesn't invert diverted movement itself.
        let sign = if cfg.scroll.natural { -1.0 } else { 1.0 };
        let per_count =
            sign * PER_NOTCH / f64::from(multiplier) * speed_factor(speed, SCROLL_NATIVE);
        let scaler = Scaler::new(per_count, smooth);
        match self.main.as_mut() {
            Some(m) => {
                if m.scaler.per_count != scaler.per_count || m.scaler.smooth != smooth {
                    m.scaler = scaler;
                }
                m.multiplier = multiplier;
                m.index = index;
            }
            None => {
                self.main = Some(Main {
                    index,
                    before,
                    multiplier,
                    scaler,
                });
                log.push(format!(
                    "scroll wheel run by HeyMouse: speed {speed}, {}",
                    if smooth { "smooth" } else { "line by line" }
                ));
            }
        }
        Ok(())
    }

    fn sync_thumb<T: Transport>(
        &mut self,
        dev: &mut Device<T>,
        cfg: &Config,
        can_scroll: bool,
        log: &mut Vec<String>,
    ) -> Result<(), Error> {
        let speed = cfg.thumb_wheel.speed;
        let inverted = cfg.thumb_wheel.inverted;
        let want = can_scroll && speed != THUMB_NATIVE;
        if !want {
            if self.thumb.take().is_some() {
                dev.set_thumb_wheel(false, inverted)?;
                log.push("thumb wheel scrolls on its own again".into());
            }
            return Ok(());
        }
        let info = dev.thumb_wheel_info()?;
        // Direction is done here, so the mouse's own inversion is off.
        dev.set_thumb_wheel(true, false)?;
        let index = dev
            .known_features()
            .get(&THUMB_WHEEL)
            .map(|f| f.index)
            .ok_or(Error::FeatureNotSupported(THUMB_WHEEL))?;
        // As far as the wheel scrolls on its own: `native_resolution` notches
        // per turn, where diverted it counts `diverted_resolution` per turn.
        let per_turn =
            f64::from(info.native_resolution.max(1)) / f64::from(info.diverted_resolution.max(1));
        let mut sign = if info.positive_is_right { 1.0 } else { -1.0 };
        if inverted {
            sign = -sign;
        }
        let per_count = sign * PER_NOTCH * per_turn * speed_factor(speed, THUMB_NATIVE);
        let fresh = self.thumb.is_none();
        let keep = self
            .thumb
            .as_ref()
            .is_some_and(|t| t.scaler.per_count == per_count);
        if !keep {
            self.thumb = Some(Thumb {
                index,
                scaler: Scaler::new(per_count, true),
            });
        } else if let Some(t) = self.thumb.as_mut() {
            t.index = index;
        }
        if fresh {
            log.push(format!("thumb wheel run by HeyMouse: speed {speed}"));
        }
        Ok(())
    }

    /// Scrolls for a diverted wheel's movement in `report`. Returns which
    /// wheel turned, or `None` when the report isn't about a diverted wheel.
    pub fn report<S: InputSink>(
        &mut self,
        report: &Report,
        runner: Option<&mut Runner<S>>,
    ) -> Option<Turned> {
        let (turned, horizontal, amount) = if let Some(m) = self.main.as_mut() {
            if let Some(w) = WheelMovement::parse(report, m.index) {
                // A low-resolution report counts whole notches.
                let counts = if w.high_resolution {
                    i32::from(w.delta)
                } else {
                    i32::from(w.delta) * i32::from(m.multiplier)
                };
                (Turned::Main, false, m.scaler.feed(counts))
            } else {
                return self.thumb_report(report, runner);
            }
        } else {
            return self.thumb_report(report, runner);
        };
        if let (Some((hi_res, notches)), Some(r)) = (amount, runner) {
            if let Err(e) = r.wheel(horizontal, hi_res, notches) {
                eprintln!("could not scroll: {e}");
            }
        }
        Some(turned)
    }

    fn thumb_report<S: InputSink>(
        &mut self,
        report: &Report,
        runner: Option<&mut Runner<S>>,
    ) -> Option<Turned> {
        let t = self.thumb.as_mut()?;
        let e = ThumbWheelEvent::parse(report, t.index)?;
        if e.rotation == 0 {
            return Some(Turned::Thumb);
        }
        if let (Some((hi_res, notches)), Some(r)) = (t.scaler.feed(i32::from(e.rotation)), runner) {
            if let Err(e) = r.wheel(true, hi_res, notches) {
                eprintln!("could not scroll: {e}");
            }
        }
        Some(Turned::Thumb)
    }

    /// The mouse slept, reconnected or went away: it gave the wheels back
    /// on its own, so there's nothing to undo.
    pub fn forget(&mut self) {
        self.main = None;
        self.thumb = None;
    }

    /// Gives both wheels back, for a clean stop.
    pub fn give_back<T: Transport>(&mut self, dev: &mut Device<T>, cfg: &Config) -> Vec<String> {
        let mut log = Vec::new();
        if let Some(m) = self.main.take() {
            if let Err(e) = dev.restore_wheel(m.before, cfg.scroll.natural) {
                log.push(format!("could not give the scroll wheel back: {e}"));
            }
        }
        if self.thumb.take().is_some() {
            if let Err(e) = dev.set_thumb_wheel(false, cfg.thumb_wheel.inverted) {
                log.push(format!("could not give the thumb wheel back: {e}"));
            }
        }
        log
    }

    /// Whether any wheel is diverted.
    pub fn any(&self) -> bool {
        self.main.is_some() || self.thumb.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_is_the_wheels_own_at_native() {
        assert_eq!(speed_factor(SCROLL_NATIVE, SCROLL_NATIVE), 1.0);
        assert_eq!(speed_factor(THUMB_NATIVE, THUMB_NATIVE), 1.0);
        assert_eq!(speed_factor(1, SCROLL_NATIVE), 0.25);
        assert_eq!(speed_factor(100, SCROLL_NATIVE), 3.0);
        assert!(speed_factor(80, SCROLL_NATIVE) > 1.0);
        assert!(speed_factor(30, SCROLL_NATIVE) < 1.0);
    }

    #[test]
    fn smooth_sends_fine_steps_and_a_notch_every_120() {
        // 8 counts a notch at the wheel's own speed: 15 units a count.
        let mut s = Scaler::new(15.0, true);
        let mut total = 0;
        let mut notches = 0;
        for _ in 0..16 {
            let (h, n) = s.feed(1).unwrap();
            assert_eq!(h, 15);
            total += h;
            notches += n;
        }
        assert_eq!((total, notches), (240, 2));
    }

    #[test]
    fn line_by_line_waits_for_a_whole_notch() {
        let mut s = Scaler::new(15.0, false);
        for _ in 0..7 {
            assert_eq!(s.feed(1), None);
        }
        assert_eq!(s.feed(1), Some((120, 1)));
        // Twice as fast: every 4 counts is a notch.
        let mut fast = Scaler::new(30.0, false);
        assert_eq!(fast.feed(4), Some((120, 1)));
    }

    #[test]
    fn turning_back_starts_afresh() {
        let mut s = Scaler::new(15.0, false);
        assert_eq!(s.feed(7), None);
        // Without the reset, one count back would cancel only part of the
        // seven, and the next six back would scroll nothing.
        for _ in 0..7 {
            assert_eq!(s.feed(-1), None);
        }
        assert_eq!(s.feed(-1), Some((-120, -1)));
    }

    #[test]
    fn slow_speeds_keep_the_fraction() {
        // A quarter of the speed: 3.75 units a count. Four counts make
        // 15 units, with nothing lost to rounding.
        let mut s = Scaler::new(3.75, true);
        let sent: i32 = (0..4).map(|_| s.feed(1).unwrap().0).sum();
        assert_eq!(sent, 15);
    }

    /// The whole path: a faster speed diverts the wheel, and one notch of
    /// movement (8 counts) scrolls three notches through the virtual mouse.
    #[test]
    fn diverts_and_scrolls_faster() {
        use heymouse_actions::{RawEvent, RecordingSink};
        use hidpp::MockTransport;

        let mut mock = MockTransport::new()
            .expect(
                &[0x10, 0xFF, 0x00, 0x01, 0x21, 0x21],
                &[&[0x11, 0xFF, 0x00, 0x01, 0x0C, 0x00, 0x00]],
            )
            // The kernel has high resolution on.
            .expect(
                &[0x10, 0xFF, 0x0C, 0x12],
                &[&[0x11, 0xFF, 0x0C, 0x12, 0x02]],
            )
            .expect(
                &[0x10, 0xFF, 0x0C, 0x03],
                &[&[0x11, 0xFF, 0x0C, 0x03, 0x08, 0x0C, 0x18, 0x00]],
            )
            .expect(
                &[0x10, 0xFF, 0x0C, 0x14],
                &[&[0x11, 0xFF, 0x0C, 0x14, 0x02]],
            )
            .expect(
                &[0x10, 0xFF, 0x0C, 0x25, 0x03],
                &[&[0x11, 0xFF, 0x0C, 0x25, 0x03]],
            );
        let mut cfg = Config::default();
        cfg.scroll.speed = 100;
        let mut w = SlotWheels::default();
        let mut dev = Device::new(&mut mock, 0xFF);
        let log = w.sync(&mut dev, &cfg, true);
        drop(dev);
        assert!(mock.is_done(), "{:?}", mock.written());
        assert_eq!(log, ["scroll wheel run by HeyMouse: speed 100, smooth"]);

        let mut runner = Runner::new(RecordingSink::default());
        let mut bytes = [0u8; 20];
        bytes[..7].copy_from_slice(&[0x11, 0xFF, 0x0C, 0x00, 0x10, 0x00, 0x08]);
        let report = Report::parse(&bytes).unwrap();
        assert_eq!(w.report(&report, Some(&mut runner)), Some(Turned::Main));
        assert_eq!(
            runner.sink().frames,
            [vec![RawEvent::rel(0x0B, 360), RawEvent::rel(0x08, 3)]]
        );
    }

    /// At the wheel's own speed and smoothness nothing is diverted.
    #[test]
    fn leaves_the_wheel_alone_at_its_own_settings() {
        use hidpp::MockTransport;

        let mut mock = MockTransport::new()
            .expect(
                &[0x10, 0xFF, 0x00, 0x01, 0x21, 0x21],
                &[&[0x11, 0xFF, 0x00, 0x01, 0x0C, 0x00, 0x00]],
            )
            .expect(
                &[0x10, 0xFF, 0x0C, 0x12],
                &[&[0x11, 0xFF, 0x0C, 0x12, 0x02]],
            );
        let mut w = SlotWheels::default();
        let mut dev = Device::new(&mut mock, 0xFF);
        assert!(w.sync(&mut dev, &Config::default(), true).is_empty());
        drop(dev);
        assert!(mock.is_done(), "{:?}", mock.written());
        assert!(!w.any());
    }
}
