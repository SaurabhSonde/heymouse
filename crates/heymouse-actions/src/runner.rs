//! Turns button presses into input events.

use std::io;

use crate::action::{Action, ScrollDirection};
use crate::keys::rel;
use crate::output::{InputSink, RawEvent};

/// Something an action asks the service to do that isn't an input event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Run this command. [`spawn_command`](crate::spawn_command) does it.
    Run(String),
    SwitchProfile(String),
    OpenRing,
    /// Open (`true`) or close (`false`) GNOME's window overview.
    Overview(bool),
}

/// Presses actions while their button is held and releases them after.
///
/// A key shortcut, click or media key goes down when the button goes down
/// and comes up when the button comes up, so holding a button mapped to
/// `Shift` holds Shift, and a button mapped to a click can drag. Scrolling
/// happens once, on press. Commands, profile switches and the ring are
/// returned as an [`Effect`] for the service to carry out.
///
/// Buttons are told apart by any `u16` id; the service uses the mouse's
/// control id.
pub struct Runner<S: InputSink> {
    sink: S,
    /// For each button that is down, the key and button codes it holds, in
    /// the order they went down.
    held: Vec<(u16, Vec<u16>)>,
}

impl<S: InputSink> Runner<S> {
    pub fn new(sink: S) -> Self {
        Runner {
            sink,
            held: Vec::new(),
        }
    }

    /// The button `button` went down and is mapped to `action`.
    ///
    /// If an error is returned, whatever did go down is still remembered, so
    /// [`release`](Self::release) or [`release_all`](Self::release_all) can
    /// still lift it.
    pub fn press(&mut self, button: u16, action: &Action) -> io::Result<Option<Effect>> {
        // A second press without a release means we missed the release.
        // Lift the old keys first so nothing stays stuck.
        self.release(button)?;
        match action {
            Action::Shortcut(s) => {
                let codes: Vec<u16> = s.press_order().map(|k| k.0).collect();
                self.hold(button, &codes)?;
                Ok(None)
            }
            Action::Click(b) => {
                self.hold(button, &[b.code()])?;
                Ok(None)
            }
            Action::Media(m) => {
                self.hold(button, &[m.key().0])?;
                Ok(None)
            }
            Action::Scroll { direction, notches } => {
                self.scroll(*direction, *notches)?;
                Ok(None)
            }
            Action::Run(cmd) => Ok(Some(Effect::Run(cmd.clone()))),
            Action::SwitchProfile(p) => Ok(Some(Effect::SwitchProfile(p.clone()))),
            Action::OpenRing => Ok(Some(Effect::OpenRing)),
            Action::Overview(show) => Ok(Some(Effect::Overview(*show))),
            Action::Nothing => Ok(None),
        }
    }

    /// The button `button` came up. Lifts whatever it was holding, in the
    /// reverse order it went down. Does nothing if it held nothing.
    pub fn release(&mut self, button: u16) -> io::Result<()> {
        let Some(pos) = self.held.iter().position(|(b, _)| *b == button) else {
            return Ok(());
        };
        let (_, codes) = self.held.remove(pos);
        let mut result = Ok(());
        for &code in codes.iter().rev() {
            // Keep going after an error so one failure doesn't leave the
            // other keys down.
            if let Err(e) = self.sink.send(&[RawEvent::key(code, false)]) {
                result = result.and(Err(e));
            }
        }
        result
    }

    /// Lifts everything every button is holding. Call this when the mouse
    /// disconnects, when settings change, and before shutting down.
    pub fn release_all(&mut self) -> io::Result<()> {
        let mut result = Ok(());
        while let Some((button, _)) = self.held.last() {
            let button = *button;
            if let Err(e) = self.release(button) {
                result = result.and(Err(e));
            }
        }
        result
    }

    /// Presses and releases an action at once, for choices that aren't tied
    /// to a held button, like picking a slice of the action ring.
    pub fn tap(&mut self, action: &Action) -> io::Result<Option<Effect>> {
        const TAP: u16 = u16::MAX;
        let effect = self.press(TAP, action)?;
        self.release(TAP)?;
        Ok(effect)
    }

    /// Whether any button is holding a key or click down.
    pub fn is_holding(&self) -> bool {
        !self.held.is_empty()
    }

    pub fn sink(&self) -> &S {
        &self.sink
    }

    pub fn sink_mut(&mut self) -> &mut S {
        &mut self.sink
    }

    fn hold(&mut self, button: u16, codes: &[u16]) -> io::Result<()> {
        self.held.push((button, Vec::with_capacity(codes.len())));
        let slot = self.held.len() - 1;
        for &code in codes {
            // Remember the key before sending it: if the send fails half way
            // the kernel may still have seen it, and a stray key-up is harmless.
            self.held[slot].1.push(code);
            // One key per frame, the way a person presses a shortcut. Some
            // apps miss a modifier that arrives in the same frame as the key.
            self.sink.send(&[RawEvent::key(code, true)])?;
        }
        Ok(())
    }

    /// Scrolls by `hi_res` high-resolution units (120 to a notch) and
    /// `notches` whole notches, up or right positive, in one frame. For a
    /// wheel the service scrolls for (see heymoused's wheels module): the
    /// caller keeps count, so `notches` steps once for every 120 units
    /// sent, the way a real mouse reports both axes.
    pub fn wheel(&mut self, horizontal: bool, hi_res: i32, notches: i32) -> io::Result<()> {
        let (axis, hi) = if horizontal {
            (rel::HWHEEL, rel::HWHEEL_HI_RES)
        } else {
            (rel::WHEEL, rel::WHEEL_HI_RES)
        };
        let mut frame = Vec::with_capacity(2);
        if hi_res != 0 {
            frame.push(RawEvent::rel(hi, hi_res));
        }
        if notches != 0 {
            frame.push(RawEvent::rel(axis, notches));
        }
        if frame.is_empty() {
            return Ok(());
        }
        self.sink.send(&frame)
    }

    fn scroll(&mut self, direction: ScrollDirection, notches: u8) -> io::Result<()> {
        let n = i32::from(notches);
        // Wheel values follow the kernel: up and right are positive.
        let (axis, hi_res, value) = match direction {
            ScrollDirection::Up => (rel::WHEEL, rel::WHEEL_HI_RES, n),
            ScrollDirection::Down => (rel::WHEEL, rel::WHEEL_HI_RES, -n),
            ScrollDirection::Right => (rel::HWHEEL, rel::HWHEEL_HI_RES, n),
            ScrollDirection::Left => (rel::HWHEEL, rel::HWHEEL_HI_RES, -n),
        };
        // Send both the classic and the high-resolution axis, as real mice
        // do, so old and new apps both scroll by the same amount.
        self.sink.send(&[
            RawEvent::rel(hi_res, value * rel::HI_RES_PER_NOTCH),
            RawEvent::rel(axis, value),
        ])
    }
}

impl<S: InputSink> Drop for Runner<S> {
    /// Lifts anything still held, so leaving early (an error, a panic, or
    /// simply forgetting to call [`release_all`](Runner::release_all)) never
    /// leaves a key down.
    fn drop(&mut self) {
        let _ = self.release_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{EventKind, RecordingSink};

    fn a(s: &str) -> Action {
        s.parse().unwrap()
    }

    fn keys(frames: &[Vec<RawEvent>]) -> Vec<(u16, i32)> {
        frames
            .iter()
            .flatten()
            .filter(|e| e.kind == EventKind::Key)
            .map(|e| (e.code, e.value))
            .collect()
    }

    #[test]
    fn shortcut_held_while_button_held() {
        let mut r = Runner::new(RecordingSink::default());
        assert_eq!(r.press(0x53, &a("key:Ctrl+Shift+T")).unwrap(), None);
        // Ctrl, Shift, T down, one frame each.
        assert_eq!(r.sink().frames.len(), 3);
        assert_eq!(keys(&r.sink().frames), [(29, 1), (42, 1), (20, 1)]);
        assert!(r.is_holding());

        r.release(0x53).unwrap();
        // Released in reverse: T, Shift, Ctrl.
        assert_eq!(keys(&r.sink().frames)[3..], [(20, 0), (42, 0), (29, 0)]);
        assert!(!r.is_holding());
    }

    #[test]
    fn click_and_media_hold_and_release() {
        let mut r = Runner::new(RecordingSink::default());
        r.press(1, &a("click:back")).unwrap();
        r.press(2, &a("media:mute")).unwrap();
        r.release(1).unwrap();
        r.release(2).unwrap();
        assert_eq!(
            keys(&r.sink().frames),
            [(0x113, 1), (113, 1), (0x113, 0), (113, 0)]
        );
    }

    #[test]
    fn scroll_sends_both_axes_once() {
        let mut r = Runner::new(RecordingSink::default());
        r.press(1, &a("scroll:down:2")).unwrap();
        r.release(1).unwrap();
        assert_eq!(
            r.sink().frames,
            vec![vec![RawEvent::rel(0x0b, -240), RawEvent::rel(0x08, -2)]]
        );
        let mut r = Runner::new(RecordingSink::default());
        r.press(1, &a("scroll:right")).unwrap();
        assert_eq!(
            r.sink().frames,
            vec![vec![RawEvent::rel(0x0c, 120), RawEvent::rel(0x06, 1)]]
        );
    }

    #[test]
    fn effects_send_no_events() {
        let mut r = Runner::new(RecordingSink::default());
        assert_eq!(
            r.press(1, &a("run:echo hi")).unwrap(),
            Some(Effect::Run("echo hi".into()))
        );
        assert_eq!(
            r.press(2, &a("profile:Work")).unwrap(),
            Some(Effect::SwitchProfile("Work".into()))
        );
        assert_eq!(r.press(3, &a("ring")).unwrap(), Some(Effect::OpenRing));
        assert_eq!(
            r.press(4, &a("overview:show")).unwrap(),
            Some(Effect::Overview(true))
        );
        assert_eq!(r.press(4, &a("none")).unwrap(), None);
        for b in 1..=4 {
            r.release(b).unwrap();
        }
        assert!(r.sink().frames.is_empty());
    }

    #[test]
    fn release_of_unknown_button_does_nothing() {
        let mut r = Runner::new(RecordingSink::default());
        r.release(9).unwrap();
        assert!(r.sink().frames.is_empty());
    }

    #[test]
    fn repeated_press_lifts_the_old_keys_first() {
        let mut r = Runner::new(RecordingSink::default());
        r.press(1, &a("key:Alt")).unwrap();
        r.press(1, &a("key:Alt")).unwrap();
        assert_eq!(keys(&r.sink().frames), [(56, 1), (56, 0), (56, 1)]);
    }

    #[test]
    fn release_all_lifts_everything() {
        let mut r = Runner::new(RecordingSink::default());
        r.press(1, &a("key:Ctrl+C")).unwrap();
        r.press(2, &a("click:left")).unwrap();
        r.release_all().unwrap();
        let k = keys(&r.sink().frames);
        assert_eq!(k[3..], [(0x110, 0), (46, 0), (29, 0)]);
        assert!(!r.is_holding());
    }

    #[test]
    fn dropping_the_runner_lifts_held_keys() {
        let mut sink = RecordingSink::default();
        {
            let mut r = Runner::new(&mut sink);
            r.press(1, &a("key:Ctrl+Z")).unwrap();
        }
        assert_eq!(keys(&sink.frames), [(29, 1), (44, 1), (44, 0), (29, 0)]);
    }

    #[test]
    fn tap_presses_and_releases() {
        let mut r = Runner::new(RecordingSink::default());
        r.tap(&a("key:Super")).unwrap();
        assert_eq!(keys(&r.sink().frames), [(125, 1), (125, 0)]);
        assert!(!r.is_holding());
    }

    #[test]
    fn failed_send_still_releases_what_went_down() {
        let mut r = Runner::new(RecordingSink {
            fail_after: Some(1),
            ..Default::default()
        });
        // Ctrl goes down, then the sink breaks before Z.
        assert!(r.press(1, &a("key:Ctrl+Z")).is_err());
        assert!(r.is_holding());
        // The sink is still broken, but the runner forgets the keys anyway
        // so it won't keep retrying them.
        assert!(r.release_all().is_err());
        assert!(!r.is_holding());

        // With a working sink, the release reaches it for both keys.
        let mut r = Runner::new(RecordingSink {
            fail_after: Some(1),
            ..Default::default()
        });
        let _ = r.press(1, &a("key:Ctrl+Z"));
        r.sink_mut().fail_after = None;
        r.release(1).unwrap();
        assert_eq!(keys(&r.sink().frames), [(29, 1), (44, 0), (29, 0)]);
    }
}
