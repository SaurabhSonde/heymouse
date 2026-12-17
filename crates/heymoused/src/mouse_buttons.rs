//! Diverting one mouse's buttons for the active profile, reading their
//! presses, and doing what [`Buttons`] decides.
//!
//! Only temporary diversion is used (see `hidpp`'s reprogrammable controls
//! feature). The mouse drops it by itself when it sleeps or reconnects, so
//! a button can never stay dead after HeyMouse stops, even if it is killed.
//! A button another tool diverted *persistently* is left alone.

use std::collections::BTreeMap;

use heymouse_actions::{spawn_command, Effect, InputSink, Runner};
use heymouse_config::{Binding, Config, HapticPattern};
use hidpp::feature_ids::{HIRES_WHEEL, REPROG_CONTROLS_V4};
use hidpp::features::haptics::{HapticCapabilities, HapticPlayer, Waveform};
use hidpp::features::reprog_controls::{
    control_name, ButtonEdge, ControlEvent, ControlInfo, HeldTracker,
};
use hidpp::features::smartshift::{SmartShiftChange, WheelMode};
use hidpp::{Device, Report, Result, Transport};

use crate::buttons::{
    divert_changes, needs_movement, next_dpi, Buttons, Output, MANAGED, MODE_SHIFT,
};

fn label(cid: u16) -> String {
    match control_name(cid) {
        Some(n) => n.to_string(),
        None => format!("control {cid:#06x}"),
    }
}

/// The buttons of one connected mouse.
pub struct SlotButtons {
    feature_index: u8,
    /// The high-resolution wheel feature, whose ratchet switch event says
    /// the wheel changed between ratchet and free spin.
    wheel_index: Option<u8>,
    /// The divertable controls this mouse has, among those HeyMouse manages.
    controls: Vec<ControlInfo>,
    /// Diverted now, with whether movement is reported.
    diverted: BTreeMap<u16, bool>,
    held: HeldTracker,
    engine: Buttons,
    /// The haptic motor, for the ring's ticks.
    pub haptics: HapticTicker,
}

impl SlotButtons {
    /// Reads the mouse's buttons. `None` if it has no reprogrammable
    /// controls. A temporary diversion left over from a HeyMouse that
    /// stopped without cleaning up is noticed here, so `sync` can give the
    /// button back if the profile doesn't want it.
    pub fn open<T: Transport>(
        dev: &mut Device<T>,
        config: &Config,
        profile: &str,
    ) -> Result<Option<SlotButtons>> {
        let Some(info) = dev.feature(REPROG_CONTROLS_V4)? else {
            return Ok(None);
        };
        let controls: Vec<ControlInfo> = dev
            .controls()?
            .into_iter()
            .filter(|c| c.flags.divertable() && MANAGED.contains(&c.cid))
            .collect();
        let mut diverted = BTreeMap::new();
        for c in &controls {
            let r = dev.control_reporting(c.cid)?;
            if r.diverted() && !r.persistently_diverted() {
                diverted.insert(c.cid, r.raw_xy());
            }
        }
        Ok(Some(SlotButtons {
            feature_index: info.index,
            wheel_index: None,
            controls,
            diverted,
            held: HeldTracker::new(),
            engine: Buttons::new(config, profile),
            haptics: HapticTicker::default(),
        }))
    }

    /// Finds the high-resolution wheel, so a mode shift press the mouse
    /// handles itself can still be shown in the app. Only reads; a mouse
    /// without it just doesn't light mode shift.
    pub fn watch_wheel<T: Transport>(&mut self, dev: &mut Device<T>) {
        self.wheel_index = dev.feature(HIRES_WHEEL).ok().flatten().map(|f| f.index);
    }

    /// Diverts what the profile changes and gives back the rest. Without
    /// a way to send input (`can_send_input` false) only the buttons that
    /// change the mouse itself are diverted, so no button goes dead.
    /// Returns a line for each change.
    pub fn sync<T: Transport>(&mut self, dev: &mut Device<T>, can_send_input: bool) -> Vec<String> {
        let want: BTreeMap<u16, bool> = self
            .engine
            .bindings()
            .iter()
            .filter(|(_, b)| can_send_input || matches!(b, Binding::ScrollMode | Binding::DpiCycle))
            .filter_map(|(cid, b)| {
                let c = self.controls.iter().find(|c| c.cid == *cid)?;
                Some((*cid, needs_movement(b) && c.flags.raw_xy()))
            })
            .collect();
        let (undivert, divert) = divert_changes(&self.diverted, &want);
        let mut lines = Vec::new();
        for cid in undivert {
            let Some(c) = self.controls.iter().find(|c| c.cid == cid) else {
                continue;
            };
            match dev.set_divert(c, false, false) {
                Ok(()) => {
                    self.diverted.remove(&cid);
                    lines.push(format!("{} back to normal", label(cid)));
                }
                Err(e) => lines.push(format!("could not give back {}: {e}", label(cid))),
            }
        }
        for (cid, raw) in divert {
            let Some(c) = self.controls.iter().find(|c| c.cid == cid) else {
                continue;
            };
            match dev.set_divert(c, true, raw) {
                Ok(()) => {
                    self.diverted.insert(cid, raw);
                    let what = self.engine.bindings().get(&cid).map(ToString::to_string);
                    lines.push(format!("{} -> {}", label(cid), what.unwrap_or_default()));
                }
                Err(e) => lines.push(format!("could not divert {}: {e}", label(cid))),
            }
        }
        lines
    }

    /// Switches profile; anything held is let go.
    pub fn set_profile(&mut self, config: &Config, profile: &str) -> Vec<Output> {
        self.engine.set_profile(config, profile)
    }

    /// Reads one report from the mouse. `None` if it isn't a button event.
    pub fn report(&mut self, report: &Report) -> Option<(Vec<ButtonEdge>, Vec<Output>)> {
        if let Some(edges) = self.ratchet_switch(report) {
            return Some((edges, Vec::new()));
        }
        match ControlEvent::parse(report, self.feature_index)? {
            ControlEvent::Held(snapshot) => {
                let edges = self.held.update(snapshot);
                let out = edges.iter().flat_map(|e| self.engine.edge(*e)).collect();
                Some((edges, out))
            }
            ControlEvent::RawXy { dx, dy } => Some((Vec::new(), self.engine.motion(dx, dy))),
        }
    }

    /// The mode shift button, when the mouse handles it itself, never
    /// reports a press; the mouse only says the wheel changed between
    /// ratchet and free spin (high-resolution wheel event 1). That is
    /// passed on as a quick press and release of mode shift, for the app
    /// to light, and nothing else is done with it. A diverted mode shift
    /// reports its own presses instead.
    fn ratchet_switch(&self, report: &Report) -> Option<Vec<ButtonEdge>> {
        let index = self.wheel_index?;
        if report.feature_index() != index || report.function() != 1 || report.sw_id() != 0 {
            return None;
        }
        if self.diverted.contains_key(&MODE_SHIFT) {
            return Some(Vec::new());
        }
        Some(vec![
            ButtonEdge::Pressed(MODE_SHIFT),
            ButtonEdge::Released(MODE_SHIFT),
        ])
    }

    /// Whether this mouse's ring is pinned open.
    pub fn ring_pinned(&self) -> bool {
        self.engine.ring_pinned()
    }

    /// See [`Buttons::ring_pick`].
    pub fn ring_pick(&mut self, slot: Option<usize>) -> Vec<Output> {
        self.engine.ring_pick(slot)
    }

    /// See [`Buttons::ring_hover`].
    pub fn ring_hover(&self, slot: usize) -> Vec<Output> {
        self.engine.ring_hover(slot)
    }

    /// Lets go of everything, for when the mouse sleeps or goes away. The
    /// mouse has already dropped its diversions then.
    pub fn forget(&mut self) -> Vec<Output> {
        self.held.release_all();
        self.diverted.clear();
        self.engine.release_all()
    }

    /// Lets go of anything held but keeps track of what is diverted, for a
    /// clean stop just before [`give_back`](Self::give_back).
    pub fn forget_holds(&mut self) -> Vec<Output> {
        self.held.release_all();
        self.engine.release_all()
    }

    /// Gives every diverted button back, for a clean stop.
    pub fn give_back<T: Transport>(&mut self, dev: &mut Device<T>) -> Vec<String> {
        let mut lines = Vec::new();
        for (cid, _) in std::mem::take(&mut self.diverted) {
            if let Some(c) = self.controls.iter().find(|c| c.cid == cid) {
                if let Err(e) = dev.set_divert(c, false, false) {
                    lines.push(format!(
                        "could not give back {}: {e}; it comes back when the mouse sleeps",
                        label(cid)
                    ));
                }
            }
        }
        lines
    }
}

/// What the ring overlay should do, for the GNOME extension. The service
/// sends these over D-Bus at the end of each turn, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RingSignal {
    Show(Vec<String>),
    /// A slot to light, or -1 for none.
    Highlight(i32),
    /// The ring stays open for picking with the pointer.
    Pin,
    Hide,
}

/// Turns a ring output into its signal, if it is one.
pub fn ring_signal(out: &Output) -> Option<RingSignal> {
    Some(match out {
        Output::ShowRing(labels) => RingSignal::Show(labels.clone()),
        Output::HighlightRing(slot) => {
            RingSignal::Highlight(slot.and_then(|s| i32::try_from(s).ok()).unwrap_or(-1))
        }
        Output::PinRing => RingSignal::Pin,
        Output::HideRing => RingSignal::Hide,
        _ => return None,
    })
}

/// The mouse's built-in waveforms to try for each pattern the settings
/// offer, best first. The first one the mouse lists is played.
fn waveforms(pattern: HapticPattern) -> &'static [Waveform] {
    use Waveform as W;
    match pattern {
        HapticPattern::Tick => &[W::SubtleCollision, W::SharpStateChange, W::DampStateChange],
        HapticPattern::DoubleTick => &[W::SharpCollision, W::SharpStateChange],
        HapticPattern::Bump => &[W::DampCollision, W::DampStateChange],
        HapticPattern::Buzz => &[W::Square, W::AngryAlert],
        HapticPattern::RampUp => &[W::Wave, W::Completed],
        HapticPattern::Heartbeat => &[W::Knock, W::HappyAlert],
    }
}

/// The waveform to play for `pattern` on a mouse that can play `caps`.
pub fn waveform_for(pattern: HapticPattern, caps: HapticCapabilities) -> Option<Waveform> {
    waveforms(pattern)
        .iter()
        .copied()
        .find(|w| caps.supports(*w))
}

/// Plays the ring's ticks on one mouse. What the mouse can play is read on
/// the first tick and kept, so later ticks are one request each. If the
/// mouse has no haptics, or a tick fails, ticks stop until the mouse
/// reconnects, with one line in the log, so a flick never floods it.
#[derive(Debug, Default)]
pub struct HapticTicker {
    state: TickerState,
}

#[derive(Debug, Default)]
enum TickerState {
    #[default]
    Unread,
    Ready(HapticPlayer),
    Off,
}

impl HapticTicker {
    /// Plays `pattern`. Returns a line to log when ticks stop.
    pub fn play<T: Transport>(
        &mut self,
        dev: &mut Device<T>,
        pattern: HapticPattern,
    ) -> Option<String> {
        if let TickerState::Unread = self.state {
            match dev.haptic_player() {
                Ok(p) => self.state = TickerState::Ready(p),
                Err(e) => {
                    self.state = TickerState::Off;
                    return Some(format!("no haptic ticks on this mouse: {e}"));
                }
            }
        }
        let TickerState::Ready(player) = self.state else {
            return None;
        };
        let Some(w) = waveform_for(pattern, player.capabilities()) else {
            self.state = TickerState::Off;
            return Some("no haptic ticks: the mouse has none of the waveforms for it".into());
        };
        match dev.play_haptic_with(&player, w) {
            Ok(()) => None,
            Err(e) => {
                self.state = TickerState::Off;
                Some(format!(
                    "haptic tick failed: {e}; no more ticks until the mouse reconnects"
                ))
            }
        }
    }
}

/// Does what the buttons asked. Input goes to `runner` when there is one;
/// wheel and speed changes and haptic ticks go to the mouse; ring changes
/// are added to `ring` for the service to send. Returns a line for each
/// thing worth logging.
pub fn run_outputs<T: Transport, S: InputSink>(
    outputs: Vec<Output>,
    dev: &mut Device<T>,
    mut runner: Option<&mut Runner<S>>,
    haptics: &mut HapticTicker,
    ring: &mut Vec<RingSignal>,
) -> Vec<String> {
    let mut lines = Vec::new();
    for out in outputs {
        if let Some(signal) = ring_signal(&out) {
            // Say what the ring does, so a ring that misbehaves can be
            // told apart from an extension that isn't loaded.
            match &signal {
                RingSignal::Show(_) => lines.push("ring opened".into()),
                RingSignal::Pin => {
                    lines.push("ring left open: point at a slot and click it, or press Esc".into())
                }
                RingSignal::Hide => lines.push("ring closed".into()),
                RingSignal::Highlight(_) => {}
            }
            ring.push(signal);
            continue;
        }
        let sent = match (&out, runner.as_deref_mut()) {
            (Output::Press(cid, a), Some(r)) => r.press(*cid, a).map(Some),
            (Output::Release(cid), Some(r)) => r.release(*cid).map(|()| None),
            (Output::Tap(a), Some(r)) => r.tap(a).map(Some),
            (Output::Press(..) | Output::Release(_) | Output::Tap(_), None) => Ok(None),
            (Output::ToggleScrollMode, _) => {
                lines.push(toggle_scroll_mode(dev));
                Ok(None)
            }
            (Output::CycleDpi, _) => {
                lines.push(cycle_dpi(dev));
                Ok(None)
            }
            (Output::Haptic(p), _) => {
                lines.extend(haptics.play(dev, *p));
                Ok(None)
            }
            // Taken out above.
            (
                Output::ShowRing(_) | Output::HighlightRing(_) | Output::PinRing | Output::HideRing,
                _,
            ) => Ok(None),
        };
        match sent {
            Ok(Some(Some(effect))) => lines.extend(effect_line(effect)),
            Ok(_) => {}
            Err(e) => lines.push(format!("could not send input: {e}")),
        }
    }
    lines
}

fn effect_line(effect: Effect) -> Option<String> {
    Some(match effect {
        Effect::Run(cmd) => match spawn_command(&cmd) {
            Ok(()) => return None,
            Err(e) => format!("could not run \"{cmd}\": {e}"),
        },
        // Profiles follow the app in front; a button that picks one is
        // not supported yet.
        Effect::SwitchProfile(p) => {
            format!("switching to profile \"{p}\" by button isn't supported yet")
        }
        // The ring is opened by a button the service watches, not by a
        // shortcut; a ring slot can't open the ring again.
        Effect::OpenRing => return None,
    })
}

fn toggle_scroll_mode<T: Transport>(dev: &mut Device<T>) -> String {
    let result = dev.smartshift().and_then(|now| {
        let mode = match now.mode {
            WheelMode::Ratchet => WheelMode::FreeSpin,
            WheelMode::FreeSpin => WheelMode::Ratchet,
        };
        dev.set_smartshift(SmartShiftChange {
            mode: Some(mode),
            ..Default::default()
        })?;
        Ok(mode)
    });
    match result {
        Ok(WheelMode::Ratchet) => "wheel: ratchet".into(),
        Ok(WheelMode::FreeSpin) => "wheel: free spin".into(),
        Err(e) => format!("could not switch the wheel: {e}"),
    }
}

/// Steps to the next speed. Until the settings change or the mouse
/// reconnects; the saved speed isn't changed.
fn cycle_dpi<T: Transport>(dev: &mut Device<T>) -> String {
    let result = dev.dpi(0).and_then(|now| {
        let list = dev.dpi_list(0)?;
        // Skip steps the mouse rounds to the speed it already has.
        let mut want = now.dpi;
        let mut dpi = now.dpi;
        for _ in 0..crate::buttons::DPI_STEPS.len() {
            want = next_dpi(want);
            dpi = list.nearest(want);
            if dpi != now.dpi {
                break;
            }
        }
        dev.set_dpi(0, dpi)?;
        Ok(dpi)
    });
    match result {
        Ok(dpi) => format!("pointer speed: {dpi} DPI"),
        Err(e) => format!("could not change the pointer speed: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buttons::{BACK, GESTURE};
    use heymouse_actions::RecordingSink;
    use heymouse_config::ALL_APPS;
    use hidpp::transport::MockTransport;

    /// A mouse in slot 2 with 0x1B04 at index 8 and three controls: left
    /// click (fixed), Back, and the gesture button. The gesture button is
    /// still diverted from an earlier run, without movement.
    fn mouse() -> MockTransport {
        MockTransport::new()
            .expect(
                &[0x10, 0x02, 0x00, 0x01, 0x1B, 0x04],
                &[&[0x11, 0x02, 0x00, 0x01, 0x08, 0x00, 0x05]],
            )
            .expect(
                &[0x10, 0x02, 0x08, 0x02],
                &[&[0x11, 0x02, 0x08, 0x02, 0x03]],
            )
            .expect(
                &[0x10, 0x02, 0x08, 0x13, 0x00],
                &[&[
                    0x11, 0x02, 0x08, 0x13, 0x00, 0x50, 0x00, 0x38, 0x01, 0x01, 0x01, 0x00, 0x00,
                ]],
            )
            .expect(
                &[0x10, 0x02, 0x08, 0x14, 0x01],
                &[&[
                    0x11, 0x02, 0x08, 0x14, 0x00, 0x53, 0x00, 0x53, 0x30, 0x02, 0x02, 0x00, 0x00,
                ]],
            )
            .expect(
                &[0x10, 0x02, 0x08, 0x15, 0x02],
                &[&[
                    0x11, 0x02, 0x08, 0x15, 0x00, 0xC3, 0x00, 0xDD, 0x30, 0x00, 0x03, 0x00, 0x01,
                ]],
            )
            // getCidReporting: Back isn't diverted, the gesture button is.
            .expect(
                &[0x10, 0x02, 0x08, 0x26, 0x00, 0x53],
                &[&[0x11, 0x02, 0x08, 0x26, 0x00, 0x53, 0x00, 0x00, 0x00]],
            )
            .expect(
                &[0x10, 0x02, 0x08, 0x27, 0x00, 0xC3],
                &[&[0x11, 0x02, 0x08, 0x27, 0x00, 0xC3, 0x01, 0x00, 0x00]],
            )
    }

    fn set(sw: u8, cid: u8, flags: u8) -> [u8; 9] {
        [0x11, 0x02, 0x08, 0x30 | sw, 0x00, cid, flags, 0x00, 0x00]
    }

    #[test]
    fn a_ratchet_switch_shows_as_a_mode_shift_press() {
        let mut mock = mouse();
        let mut dev = Device::new(&mut mock, 2);
        let mut b = SlotButtons::open(&mut dev, &Config::default(), ALL_APPS)
            .unwrap()
            .unwrap();
        b.wheel_index = Some(0x0B);
        let event = |bytes: &[u8]| {
            let mut v = bytes.to_vec();
            v.resize(20, 0);
            Report::parse(&v).unwrap()
        };
        // Event 1 of the wheel feature: now free spin.
        let (edges, out) = b.report(&event(&[0x11, 0x02, 0x0B, 0x10, 0x00])).unwrap();
        assert_eq!(
            edges,
            [
                ButtonEdge::Pressed(MODE_SHIFT),
                ButtonEdge::Released(MODE_SHIFT)
            ]
        );
        assert!(out.is_empty(), "the mouse already switched the wheel");
        // A reply from the wheel feature, or its movement event, isn't one.
        assert!(b.report(&event(&[0x11, 0x02, 0x0B, 0x13, 0x01])).is_none());
        assert!(b.report(&event(&[0x11, 0x02, 0x0B, 0x00, 0x01])).is_none());
        // Mode shift taken over by HeyMouse reports its own presses.
        b.diverted.insert(MODE_SHIFT, false);
        let (edges, _) = b.report(&event(&[0x11, 0x02, 0x0B, 0x10, 0x01])).unwrap();
        assert!(edges.is_empty());
    }

    #[test]
    fn diverts_what_the_profile_changes_and_gives_back_the_rest() {
        let mut mock = mouse()
            // Defaults: the gesture button again, now with movement.
            .expect(&set(8, 0xC3, 0x33), &[&set(8, 0xC3, 0x33)])
            // A profile that remaps Back.
            .expect(&set(9, 0x53, 0x23), &[&set(9, 0x53, 0x23)])
            // No uinput: both go back, Back first.
            .expect(&set(10, 0x53, 0x22), &[&set(10, 0x53, 0x22)])
            .expect(&set(11, 0xC3, 0x22), &[&set(11, 0xC3, 0x22)]);
        let defaults = Config::default();
        let mut dev = Device::new(&mut mock, 2);
        let mut b = SlotButtons::open(&mut dev, &defaults, ALL_APPS)
            .unwrap()
            .unwrap();
        assert_eq!(b.diverted, BTreeMap::from([(GESTURE, false)]));

        assert_eq!(b.sync(&mut dev, true), ["Gesture button -> gestures"]);
        assert!(b.sync(&mut dev, true).is_empty(), "nothing left to change");

        let mut remap = Config::from_toml(
            "[profiles.ff]\nname = \"Firefox\"\nkind = \"app\"\nmatch = \"firefox\"\nbuttons = { back = \"key:Alt+Left\" }\n",
        )
        .unwrap();
        remap.check_profiles().unwrap();
        b.set_profile(&remap, "ff");
        assert_eq!(b.sync(&mut dev, true), ["Back -> key:Alt+Left"]);

        let lines = b.sync(&mut dev, false);
        assert_eq!(
            lines,
            ["Back back to normal", "Gesture button back to normal"]
        );
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn presses_turn_into_input() {
        let mut mock = mouse().expect(&set(8, 0xC3, 0x33), &[&set(8, 0xC3, 0x33)]);
        let mut dev = Device::new(&mut mock, 2);
        // No gesture tap here: this mock mouse has no haptic motor.
        let mut config = Config::default();
        config.haptics.events.gesture.on = false;
        let mut b = SlotButtons::open(&mut dev, &config, ALL_APPS)
            .unwrap()
            .unwrap();
        b.sync(&mut dev, true);

        let event = |bytes: &[u8]| {
            let mut v = vec![0x11, 0x02, 0x08];
            v.extend_from_slice(bytes);
            v.resize(20, 0);
            Report::parse(&v).unwrap()
        };
        let (edges, out) = b.report(&event(&[0x00, 0x00, 0xC3])).unwrap();
        assert_eq!(edges, [ButtonEdge::Pressed(GESTURE)]);
        assert!(out.is_empty());
        let mut outputs = Vec::new();
        for _ in 0..40 {
            // Up: dy = -20.
            let (_, out) = b.report(&event(&[0x10, 0x00, 0x00, 0xFF, 0xEC])).unwrap();
            outputs.extend(out);
        }
        assert_eq!(outputs, [Output::Tap("key:Super+A".parse().unwrap())]);
        let (edges, out) = b.report(&event(&[0x00, 0x00, 0x00])).unwrap();
        assert_eq!(edges, [ButtonEdge::Released(GESTURE)]);
        assert!(out.is_empty());
        // A reply to some request isn't a button event.
        assert!(b.report(&event(&[0x23, 0x00, 0xC3])).is_none());

        let mut runner = Runner::new(RecordingSink::default());
        let mut ring = Vec::new();
        let lines = run_outputs(
            outputs,
            &mut dev,
            Some(&mut runner),
            &mut HapticTicker::default(),
            &mut ring,
        );
        assert!(ring.is_empty());
        assert!(lines.is_empty());
        // Super down, A down, A up, Super up, each with a sync.
        assert!(!runner.sink().frames.is_empty());
        assert!(!runner.is_holding());
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn a_held_key_is_lifted_when_the_mouse_goes_away() {
        let mut mock = mouse()
            .expect(&set(8, 0xC3, 0x33), &[&set(8, 0xC3, 0x33)])
            .expect(&set(9, 0x53, 0x23), &[&set(9, 0x53, 0x23)]);
        let mut cfg =
            Config::from_toml("[profiles.all]\nname = \"All apps\"\nkind = \"all\"\nbuttons = { back = \"key:Shift\", gesture = \"gestures\" }\n")
                .unwrap();
        cfg.check_profiles().unwrap();
        let mut dev = Device::new(&mut mock, 2);
        let mut b = SlotButtons::open(&mut dev, &cfg, ALL_APPS)
            .unwrap()
            .unwrap();
        b.sync(&mut dev, true);
        let mut v = vec![0x11, 0x02, 0x08, 0x00, 0x00, 0x53];
        v.resize(20, 0);
        let (_, out) = b.report(&Report::parse(&v).unwrap()).unwrap();
        assert_eq!(out, [Output::Press(BACK, "key:Shift".parse().unwrap())]);
        assert_eq!(b.forget(), [Output::Release(BACK)]);
        assert!(b.diverted.is_empty());
        drop(dev);
        assert!(mock.is_done());
    }
}
