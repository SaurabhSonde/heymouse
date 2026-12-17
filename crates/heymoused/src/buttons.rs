//! What the mouse's buttons do in the active profile.
//!
//! This part only decides; it doesn't touch the mouse or send input, so
//! it can be tested on its own. The service loop feeds it the presses and
//! movement the mouse reports for diverted buttons and carries out the
//! [`Output`]s it returns.
//!
//! A button is only diverted when the profile gives it something other
//! than its normal job, so with the default settings Back, Forward, the
//! middle and right buttons and the wheel-mode button keep working in the
//! mouse's own firmware, even if the service stops. Left click is never
//! diverted: the settings file can't even name it.

use std::collections::{BTreeMap, BTreeSet};

use heymouse_actions::{
    Action, Gesture, GestureSettings, GestureTracker, MouseButton, SwipeDirection, RING_SLOTS,
};
use heymouse_config::{Binding, ButtonSlot, Config, GestureSlot, HapticPattern, RingSlot};
use hidpp::features::reprog_controls::ButtonEdge;

/// Control ids from the reprogrammable controls feature (0x1B04).
pub const RIGHT: u16 = 0x0051;
pub const MIDDLE: u16 = 0x0052;
pub const BACK: u16 = 0x0053;
pub const FORWARD: u16 = 0x0056;
pub const GESTURE: u16 = 0x00C3;
pub const MODE_SHIFT: u16 = 0x00C4;
/// The MX Master 4's haptic sense panel, under the thumb. Confirmed on
/// Saurabh's MX Master 4 over Bluetooth: divertable, with raw movement.
/// Only used if the mouse lists a divertable control with this id.
pub const HAPTIC_PANEL: u16 = 0x01A0;

/// The controls HeyMouse may divert. Left click isn't one of them.
pub const MANAGED: [u16; 7] = [
    RIGHT,
    MIDDLE,
    BACK,
    FORWARD,
    GESTURE,
    MODE_SHIFT,
    HAPTIC_PANEL,
];

/// Pointer speeds the DPI cycle steps through, the same as the app's
/// presets. The mouse rounds each to a speed it supports.
pub const DPI_STEPS: [u16; 5] = [800, 1200, 1600, 3200, 4000];

/// The control behind a button slot. The thumb wheel is a wheel, not a
/// control, so it has none.
pub fn slot_cid(slot: ButtonSlot) -> Option<u16> {
    Some(match slot {
        ButtonSlot::Right => RIGHT,
        ButtonSlot::Middle => MIDDLE,
        ButtonSlot::Back => BACK,
        ButtonSlot::Forward => FORWARD,
        ButtonSlot::Gesture => GESTURE,
        ButtonSlot::ModeShift => MODE_SHIFT,
        ButtonSlot::HapticPanel => HAPTIC_PANEL,
        ButtonSlot::ThumbWheel => return None,
    })
}

const SLOTS: [ButtonSlot; 7] = [
    ButtonSlot::Right,
    ButtonSlot::Middle,
    ButtonSlot::ModeShift,
    ButtonSlot::Forward,
    ButtonSlot::Back,
    ButtonSlot::HapticPanel,
    ButtonSlot::Gesture,
];

/// True when `binding` is what the button already does without HeyMouse,
/// so there's no need to divert it.
fn is_native(slot: ButtonSlot, binding: &Binding) -> bool {
    let click = |b| *binding == Binding::Action(Action::Click(b));
    match slot {
        ButtonSlot::Right => click(MouseButton::Right),
        ButtonSlot::Middle => click(MouseButton::Middle),
        ButtonSlot::Back => click(MouseButton::Back),
        ButtonSlot::Forward => click(MouseButton::Forward),
        ButtonSlot::ModeShift => *binding == Binding::ScrollMode,
        // These do nothing useful on their own.
        ButtonSlot::Gesture | ButtonSlot::HapticPanel => {
            *binding == Binding::Action(Action::Nothing)
        }
        ButtonSlot::ThumbWheel => true,
    }
}

/// The buttons to divert for profile `id`, with what each does.
pub fn wanted(config: &Config, id: &str) -> BTreeMap<u16, Binding> {
    SLOTS
        .iter()
        .filter_map(|&slot| {
            let binding = config.button(id, slot)?;
            if is_native(slot, binding) {
                return None;
            }
            // Wheel bindings mean nothing on a button. Switching profile by
            // button isn't built yet, so a button bound to it keeps its
            // normal job for now instead of doing nothing.
            if matches!(
                binding,
                Binding::HorizontalScroll
                    | Binding::Zoom
                    | Binding::Action(Action::SwitchProfile(_))
            ) {
                return None;
            }
            Some((slot_cid(slot)?, binding.clone()))
        })
        .collect()
}

/// Whether a button bound to `binding` needs the mouse's movement while
/// it is held. The ring doesn't: it is picked from with the pointer, so
/// the pointer keeps moving while its button is down.
pub fn needs_movement(binding: &Binding) -> bool {
    matches!(binding, Binding::Gestures)
}

/// The next pointer speed in the cycle after `current`.
pub fn next_dpi(current: u16) -> u16 {
    DPI_STEPS
        .iter()
        .copied()
        .find(|&d| d > current)
        .unwrap_or(DPI_STEPS[0])
}

/// Something for the service to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    /// Hold this action down while the button is held.
    Press(u16, Action),
    /// Lift what button `u16` holds.
    Release(u16),
    /// Do this action once.
    Tap(Action),
    /// Switch the main wheel between ratchet and free spin.
    ToggleScrollMode,
    /// Step to the next pointer speed.
    CycleDpi,
    /// Draw the action ring at the pointer with these labels, one per
    /// slot, clockwise from the top. An empty label is an empty slot.
    ShowRing(Vec<String>),
    /// Light this ring slot, or none when the pointer is back at the
    /// centre.
    HighlightRing(Option<usize>),
    /// Keep the ring open after the button came up, for picking with the
    /// pointer. The overlay reports the pick back (see
    /// [`Buttons::ring_pick`]).
    PinRing,
    /// Close the ring. A lit slot shows as the one that ran.
    HideRing,
    /// Play this pattern on the mouse's haptic motor.
    Haptic(HapticPattern),
}

fn gesture_slot(g: Gesture) -> GestureSlot {
    match g {
        Gesture::Tap => GestureSlot::Press,
        Gesture::Swipe(SwipeDirection::Up) => GestureSlot::Up,
        Gesture::Swipe(SwipeDirection::Down) => GestureSlot::Down,
        Gesture::Swipe(SwipeDirection::Left) => GestureSlot::Left,
        Gesture::Swipe(SwipeDirection::Right) => GestureSlot::Right,
    }
}

/// The buttons of one mouse.
pub struct Buttons {
    bindings: BTreeMap<u16, Binding>,
    gestures: BTreeMap<GestureSlot, Binding>,
    tracker: GestureTracker,
    /// The button doing gestures right now, if any.
    gesture_button: Option<u16>,
    /// Buttons whose action is held down.
    holding: BTreeSet<u16>,
    /// What each ring slot does, clockwise from the top.
    ring_slots: Vec<Option<Binding>>,
    /// The ring is open: it opens on its button's press and stays open
    /// until a slot is clicked with the pointer or it is closed.
    ring_pinned: bool,
    /// A button whose press opened or closed the ring; its release does
    /// nothing, so letting go never runs a slot.
    ring_swallow: Option<u16>,
    /// The tick to play as the ring opens and moves between slots, if the
    /// settings want one.
    ring_tick: Option<HapticPattern>,
    /// The tap to play when a swipe is recognised, if the settings want one.
    gesture_tick: Option<HapticPattern>,
    /// The tap to play when the scroll mode changes, if the settings want one.
    mode_tick: Option<HapticPattern>,
}

impl Buttons {
    pub fn new(config: &Config, profile: &str) -> Self {
        let mut b = Buttons {
            bindings: BTreeMap::new(),
            gestures: BTreeMap::new(),
            tracker: GestureTracker::new(GestureSettings::default()),
            gesture_button: None,
            holding: BTreeSet::new(),
            ring_slots: Vec::new(),
            ring_pinned: false,
            ring_swallow: None,
            ring_tick: None,
            gesture_tick: None,
            mode_tick: None,
        };
        b.load(config, profile);
        b
    }

    fn load(&mut self, config: &Config, profile: &str) {
        self.bindings = wanted(config, profile);
        self.gestures = [
            GestureSlot::Press,
            GestureSlot::Up,
            GestureSlot::Down,
            GestureSlot::Left,
            GestureSlot::Right,
        ]
        .into_iter()
        .filter_map(|s| Some((s, config.gesture(profile, s)?.clone())))
        .collect();
        self.ring_slots = RingSlot::ALL
            .iter()
            .map(|&s| config.ring(profile, s).cloned())
            .collect();
        let events = &config.haptics.events;
        let on = |e: heymouse_config::HapticEvent| e.on.then_some(e.pattern);
        self.ring_tick = on(events.ring);
        self.gesture_tick = on(events.gesture);
        self.mode_tick = on(events.scroll_mode);
    }

    /// The ring's labels for the overlay, one per slot. A slot that does
    /// nothing is left empty.
    pub fn ring_labels(&self) -> Vec<String> {
        (0..RING_SLOTS)
            .map(|i| match self.ring_slots.get(i) {
                Some(Some(b)) if *b != Binding::Action(Action::Nothing) => b.label(),
                _ => String::new(),
            })
            .collect()
    }

    /// Whether the action ring is open.
    #[cfg(test)]
    pub fn ring_open(&self) -> bool {
        self.ring_pinned
    }

    /// Whether the ring is open, waiting for a pick.
    pub fn ring_pinned(&self) -> bool {
        self.ring_pinned
    }

    /// The overlay says which slot was picked with the pointer on a pinned
    /// ring, or that it was closed (`None`). Runs the slot. Does nothing
    /// unless the ring is pinned, so nothing can run a slot on its own.
    pub fn ring_pick(&mut self, slot: Option<usize>) -> Vec<Output> {
        if !std::mem::take(&mut self.ring_pinned) {
            return Vec::new();
        }
        match slot {
            Some(i) => self.run_slot(i),
            None => Vec::new(),
        }
    }

    /// The pointer moved onto a slot of a pinned ring: a tick.
    pub fn ring_hover(&self, slot: usize) -> Vec<Output> {
        if self.ring_pinned && slot < RING_SLOTS {
            self.ring_tick.map(Output::Haptic).into_iter().collect()
        } else {
            Vec::new()
        }
    }

    /// What each button the profile changes does.
    pub fn bindings(&self) -> &BTreeMap<u16, Binding> {
        &self.bindings
    }

    /// Switches to another profile. Anything held is let go first, so no
    /// key stays down after the switch.
    pub fn set_profile(&mut self, config: &Config, profile: &str) -> Vec<Output> {
        let out = self.release_all();
        self.load(config, profile);
        out
    }

    /// Lets go of everything, for when the mouse sleeps or disconnects.
    pub fn release_all(&mut self) -> Vec<Output> {
        self.tracker.cancel();
        self.gesture_button = None;
        let mut out: Vec<Output> = std::mem::take(&mut self.holding)
            .into_iter()
            .map(Output::Release)
            .collect();
        self.ring_swallow = None;
        let pinned = std::mem::take(&mut self.ring_pinned);
        if pinned {
            // Closed without running anything.
            out.push(Output::HighlightRing(None));
            out.push(Output::HideRing);
        }
        out
    }

    /// A one-shot binding, from a gesture.
    fn fire(&self, binding: Option<&Binding>) -> Vec<Output> {
        match binding {
            Some(Binding::Action(a)) => vec![Output::Tap(a.clone())],
            Some(Binding::ScrollMode) => self.toggle_scroll_mode(),
            Some(Binding::DpiCycle) => vec![Output::CycleDpi],
            _ => Vec::new(),
        }
    }

    /// Switch between ratchet and free spin, with a tap if the settings
    /// want one.
    fn toggle_scroll_mode(&self) -> Vec<Output> {
        let mut out = vec![Output::ToggleScrollMode];
        out.extend(self.mode_tick.map(Output::Haptic));
        out
    }

    /// A swipe that does something gets a tap first, so you feel it was
    /// recognised. A plain press of the gesture button doesn't. Nor does a
    /// swipe that changes the scroll mode, which has its own tap.
    fn finish_gesture(&self, g: Gesture) -> Vec<Output> {
        let out = self.fire(self.gestures.get(&gesture_slot(g)));
        let swipe = matches!(g, Gesture::Swipe(_));
        let has_tap = out.iter().any(|o| matches!(o, Output::Haptic(_)));
        match self.gesture_tick {
            Some(p) if swipe && !out.is_empty() && !has_tap => {
                std::iter::once(Output::Haptic(p)).chain(out).collect()
            }
            _ => out,
        }
    }

    fn busy(&self) -> bool {
        self.gesture_button.is_some() || self.ring_pinned
    }

    /// The ring's button went down: the ring opens and stays open. Only a
    /// click on a slot runs anything (see [`Buttons::ring_pick`]); letting
    /// go of the button does nothing, so a slot can't run by accident.
    fn open_ring(&mut self, cid: u16) -> Vec<Output> {
        self.ring_pinned = true;
        self.ring_swallow = Some(cid);
        let mut out = vec![Output::ShowRing(self.ring_labels()), Output::PinRing];
        out.extend(self.ring_tick.map(Output::Haptic));
        out
    }

    fn run_slot(&self, slot: usize) -> Vec<Output> {
        let binding = self.ring_slots.get(slot).and_then(Option::as_ref);
        // A slot can't open the ring again: it is closing.
        if binding == Some(&Binding::Action(Action::OpenRing)) {
            return Vec::new();
        }
        self.fire(binding)
    }

    pub fn edge(&mut self, edge: ButtonEdge) -> Vec<Output> {
        match edge {
            ButtonEdge::Pressed(cid) => match self.bindings.get(&cid) {
                // One ring or gesture at a time; a second button bound to
                // either does nothing while the first is held.
                // Pressing the ring's button again closes a pinned ring.
                Some(Binding::Action(Action::OpenRing)) if self.ring_pinned => {
                    self.ring_pinned = false;
                    self.ring_swallow = Some(cid);
                    vec![Output::HideRing]
                }
                Some(Binding::Action(Action::OpenRing)) if !self.busy() => self.open_ring(cid),
                Some(Binding::Action(Action::OpenRing)) => Vec::new(),
                Some(Binding::Action(a)) => {
                    self.holding.insert(cid);
                    vec![Output::Press(cid, a.clone())]
                }
                Some(Binding::Gestures) if !self.busy() => {
                    self.gesture_button = Some(cid);
                    self.tracker.press();
                    Vec::new()
                }
                Some(Binding::ScrollMode) => self.toggle_scroll_mode(),
                Some(Binding::DpiCycle) => vec![Output::CycleDpi],
                _ => Vec::new(),
            },
            ButtonEdge::Released(cid) => {
                if self.ring_swallow == Some(cid) {
                    self.ring_swallow = None;
                    return Vec::new();
                }
                if self.gesture_button == Some(cid) {
                    self.gesture_button = None;
                    return match self.tracker.release() {
                        Some(g) => self.finish_gesture(g),
                        None => Vec::new(),
                    };
                }
                if self.holding.remove(&cid) {
                    vec![Output::Release(cid)]
                } else {
                    Vec::new()
                }
            }
        }
    }

    /// Movement while a button that needs it is held.
    pub fn motion(&mut self, dx: i16, dy: i16) -> Vec<Output> {
        match self.tracker.motion(dx, dy) {
            Some(g) => self.finish_gesture(g),
            None => Vec::new(),
        }
    }
}

/// Which controls to change so the diverted set matches `want`. Both maps
/// go from control id to whether movement is reported. Returns the
/// controls to give back, then the ones to divert (with their movement
/// flag). A control whose movement flag changes is diverted again with the
/// new flag rather than given back first.
pub fn divert_changes(
    have: &BTreeMap<u16, bool>,
    want: &BTreeMap<u16, bool>,
) -> (Vec<u16>, Vec<(u16, bool)>) {
    let undivert = have
        .keys()
        .filter(|c| !want.contains_key(c))
        .copied()
        .collect();
    let divert = want
        .iter()
        .filter(|(c, raw)| have.get(c) != Some(raw))
        .map(|(c, raw)| (*c, *raw))
        .collect();
    (undivert, divert)
}

#[cfg(test)]
mod tests {
    use super::*;
    use heymouse_config::ALL_APPS;
    use ButtonEdge::{Pressed, Released};

    fn config(extra: &str) -> Config {
        let mut c = Config::from_toml(extra).unwrap();
        c.check_profiles().unwrap();
        c
    }

    #[test]
    fn defaults_divert_only_the_gesture_button() {
        let c = config("");
        let w = wanted(&c, ALL_APPS);
        assert_eq!(
            w.keys().copied().collect::<Vec<_>>(),
            [GESTURE, HAPTIC_PANEL]
        );
        assert_eq!(w[&GESTURE], Binding::Gestures);
        assert!(needs_movement(&w[&GESTURE]));
        // The haptic panel opens the ring, which is picked from with the
        // pointer, so the pointer keeps moving while the panel is down.
        assert_eq!(w[&HAPTIC_PANEL], Binding::Action(Action::OpenRing));
        assert!(!needs_movement(&w[&HAPTIC_PANEL]));
    }

    #[test]
    fn the_haptic_panel_can_be_remapped() {
        let c = config(
            "[profiles.all]\nname = \"All apps\"\nkind = \"all\"\nbuttons = { haptic-panel = \"media:play-pause\" }\n",
        );
        let w = wanted(&c, ALL_APPS);
        assert_eq!(
            w[&HAPTIC_PANEL],
            Binding::Action("media:play-pause".parse().unwrap())
        );
        assert!(!needs_movement(&w[&HAPTIC_PANEL]));
    }

    #[test]
    fn a_remapped_button_is_diverted_in_its_profile_only() {
        let c = config(
            r#"
[profiles.code]
name = "VS Code"
kind = "app"
match = "code"
buttons = { back = "key:Ctrl+Z", thumb-wheel = "zoom", mode-shift = "dpi-cycle" }
"#,
        );
        let w = wanted(&c, "code");
        assert_eq!(w[&BACK], Binding::Action("key:Ctrl+Z".parse().unwrap()));
        assert_eq!(w[&MODE_SHIFT], Binding::DpiCycle);
        assert!(!w.contains_key(&FORWARD));
        assert!(!wanted(&c, ALL_APPS).contains_key(&BACK));
    }

    #[test]
    fn held_action_goes_down_and_up_with_the_button() {
        let c = config("[profiles.all]\nname = \"All apps\"\nkind = \"all\"\nbuttons = { forward = \"key:Shift\" }\n");
        let mut b = Buttons::new(&c, ALL_APPS);
        let shift: Action = "key:Shift".parse().unwrap();
        assert_eq!(b.edge(Pressed(FORWARD)), [Output::Press(FORWARD, shift)]);
        assert_eq!(b.edge(Released(FORWARD)), [Output::Release(FORWARD)]);
        assert_eq!(b.edge(Released(FORWARD)), []);
    }

    #[test]
    fn gestures_from_the_profile() {
        let c = config("");
        let mut b = Buttons::new(&c, ALL_APPS);
        // Tap: press and release without moving.
        assert_eq!(b.edge(Pressed(GESTURE)), []);
        assert_eq!(
            b.edge(Released(GESTURE)),
            [Output::Tap("key:Super".parse().unwrap())]
        );
        // Swipe up fires while held, once; release adds nothing.
        b.edge(Pressed(GESTURE));
        let mut fired = Vec::new();
        for _ in 0..40 {
            fired.extend(b.motion(0, -20));
        }
        // The gesture tap is on as HeyMouse comes, so it plays first.
        assert_eq!(
            fired,
            [
                Output::Haptic(HapticPattern::DoubleTick),
                Output::Tap("overview:show".parse().unwrap())
            ]
        );
        assert_eq!(b.edge(Released(GESTURE)), []);
        // Movement with nothing held is ignored.
        assert_eq!(b.motion(0, -500), []);
    }

    #[test]
    fn wheel_and_speed_bindings() {
        let c = config(
            "[profiles.all]\nname = \"All apps\"\nkind = \"all\"\nbuttons = { back = \"scroll-mode\", forward = \"dpi-cycle\", gesture = \"gestures\" }\ngestures = { left = \"dpi-cycle\" }\n",
        );
        let mut b = Buttons::new(&c, ALL_APPS);
        assert_eq!(b.edge(Pressed(BACK)), [Output::ToggleScrollMode]);
        assert_eq!(b.edge(Released(BACK)), []);
        assert_eq!(b.edge(Pressed(FORWARD)), [Output::CycleDpi]);
        b.edge(Pressed(GESTURE));
        let fired: Vec<_> = (0..40).flat_map(|_| b.motion(-20, 0)).collect();
        assert_eq!(
            fired,
            [Output::Haptic(HapticPattern::DoubleTick), Output::CycleDpi]
        );
    }

    #[test]
    fn haptic_taps_follow_the_settings() {
        let profile = "[profiles.all]\nname = \"All apps\"\nkind = \"all\"\nbuttons = { back = \"scroll-mode\", gesture = \"gestures\" }\ngestures = { press = \"key:Super\", left = \"scroll-mode\", right = \"key:Super\" }\n";
        let swipe = |b: &mut Buttons, dx: i16| -> Vec<Output> {
            b.edge(Pressed(GESTURE));
            let mut out: Vec<Output> = (0..40).flat_map(|_| b.motion(dx, 0)).collect();
            out.extend(b.edge(Released(GESTURE)));
            out
        };

        // Scroll mode tap on, gesture tap off.
        let c = config(&format!(
            "[haptics.events.scroll_mode]\non = true\npattern = \"bump\"\n[haptics.events.gesture]\non = false\npattern = \"tick\"\n{profile}"
        ));
        let mut b = Buttons::new(&c, ALL_APPS);
        assert_eq!(
            b.edge(Pressed(BACK)),
            [
                Output::ToggleScrollMode,
                Output::Haptic(HapticPattern::Bump)
            ]
        );
        b.edge(Released(BACK));
        assert_eq!(
            swipe(&mut b, 20),
            [Output::Tap("key:Super".parse().unwrap())]
        );

        // Gesture tap on: a swipe that changes the scroll mode plays only
        // the scroll mode tap, not two in a row.
        let c = config(&format!(
            "[haptics.events.scroll_mode]\non = true\npattern = \"bump\"\n[haptics.events.gesture]\non = true\npattern = \"buzz\"\n{profile}"
        ));
        let mut b = Buttons::new(&c, ALL_APPS);
        assert_eq!(
            swipe(&mut b, -20),
            [
                Output::ToggleScrollMode,
                Output::Haptic(HapticPattern::Bump)
            ]
        );
        assert_eq!(
            swipe(&mut b, 20),
            [
                Output::Haptic(HapticPattern::Buzz),
                Output::Tap("key:Super".parse().unwrap())
            ]
        );
        // A plain press of the gesture button gets no gesture tap.
        b.edge(Pressed(GESTURE));
        assert_eq!(
            b.edge(Released(GESTURE)),
            [Output::Tap("key:Super".parse().unwrap())]
        );

        // Both off: nothing extra.
        let c = config(&format!(
            "[haptics.events.scroll_mode]\non = false\npattern = \"bump\"\n[haptics.events.gesture]\non = false\npattern = \"buzz\"\n{profile}"
        ));
        let mut b = Buttons::new(&c, ALL_APPS);
        assert_eq!(b.edge(Pressed(BACK)), [Output::ToggleScrollMode]);
    }

    #[test]
    fn switching_profile_lets_go_of_held_keys() {
        let c = config(
            r#"
[profiles.all]
name = "All apps"
kind = "all"
buttons = { back = "key:Ctrl" }

[profiles.ff]
name = "Firefox"
kind = "app"
match = "firefox"
buttons = { back = "key:Alt+Left" }
"#,
        );
        let mut b = Buttons::new(&c, ALL_APPS);
        b.edge(Pressed(BACK));
        b.edge(Pressed(GESTURE));
        assert_eq!(b.set_profile(&c, "ff"), [Output::Release(BACK)]);
        // The old hold is forgotten: its release does nothing, and the
        // gesture that was in progress is dropped.
        assert_eq!(b.edge(Released(BACK)), []);
        assert_eq!(b.edge(Released(GESTURE)), []);
        assert_eq!(
            b.edge(Pressed(BACK)),
            [Output::Press(BACK, "key:Alt+Left".parse().unwrap())]
        );
    }

    fn tick() -> Output {
        Output::Haptic(HapticPattern::Tick)
    }

    #[test]
    fn a_press_opens_the_ring_and_only_a_click_runs_a_slot() {
        let c = config("");
        let mut b = Buttons::new(&c, ALL_APPS);
        let labels = b.ring_labels();
        assert_eq!(labels[0], "Show all windows");
        assert_eq!(labels[1], "Screenshot");
        assert_eq!(labels[3], "Play or pause");
        assert_eq!(labels[4], "Mute microphone");
        assert_eq!(labels[5], "Copy");
        assert_eq!(labels.len(), 8);

        assert_eq!(
            b.edge(Pressed(HAPTIC_PANEL)),
            [Output::ShowRing(labels), Output::PinRing, tick()]
        );
        assert!(b.ring_pinned());
        // The panel's movement isn't used for the ring: the pointer picks.
        assert_eq!(b.motion(0, -500), []);
        // Letting go never runs anything; the ring stays open.
        assert_eq!(b.edge(Released(HAPTIC_PANEL)), []);
        assert!(b.ring_open());
        // Hovering a slot ticks; clicking runs it and closes the ring.
        assert_eq!(b.ring_hover(5), [tick()]);
        assert_eq!(b.ring_hover(8), []);
        // Gestures wait while the ring is open.
        assert_eq!(b.edge(Pressed(GESTURE)), []);
        assert_eq!(b.edge(Released(GESTURE)), []);
        assert_eq!(
            b.ring_pick(Some(5)),
            [Output::Tap("key:Ctrl+C".parse().unwrap())]
        );
        assert!(!b.ring_open());
        // A pick with nothing open does nothing, so nothing else can run
        // a slot.
        assert_eq!(b.ring_pick(Some(5)), []);
        assert_eq!(b.ring_hover(5), []);
    }

    #[test]
    fn a_click_while_the_panel_is_still_down_runs_once() {
        let c = config("");
        let mut b = Buttons::new(&c, ALL_APPS);
        b.edge(Pressed(HAPTIC_PANEL));
        assert_eq!(
            b.ring_pick(Some(3)),
            [Output::Tap("media:play-pause".parse().unwrap())]
        );
        // The panel coming up afterwards neither runs nor reopens.
        assert_eq!(b.edge(Released(HAPTIC_PANEL)), []);
        assert!(!b.ring_open());
    }

    #[test]
    fn the_ring_closes_on_cancel_or_another_press() {
        let c = config("");
        let mut b = Buttons::new(&c, ALL_APPS);
        b.edge(Pressed(HAPTIC_PANEL));
        b.edge(Released(HAPTIC_PANEL));
        assert_eq!(b.ring_pick(None), []);
        assert!(!b.ring_open());

        b.edge(Pressed(HAPTIC_PANEL));
        b.edge(Released(HAPTIC_PANEL));
        assert_eq!(b.edge(Pressed(HAPTIC_PANEL)), [Output::HideRing]);
        assert!(!b.ring_open());
        // That press's release doesn't open anything.
        assert_eq!(b.edge(Released(HAPTIC_PANEL)), []);
        assert!(!b.ring_open());
        // The next press opens it again.
        assert_eq!(b.edge(Pressed(HAPTIC_PANEL))[1], Output::PinRing);
    }

    #[test]
    fn the_ring_follows_the_profile_and_haptic_settings() {
        let c = config(
            r#"
[haptics.events.ring]
on = false
pattern = "tick"

[profiles.all]
name = "All apps"
kind = "all"
buttons = { gesture = "ring", haptic-panel = "none" }
ring = { up = "key:Ctrl+Alt+M", right = "none", left = "ring" }
"#,
        );
        let w = wanted(&c, ALL_APPS);
        assert_eq!(w[&GESTURE], Binding::Action(Action::OpenRing));
        assert!(!needs_movement(&w[&GESTURE]));
        assert!(!w.contains_key(&HAPTIC_PANEL));
        let mut b = Buttons::new(&c, ALL_APPS);
        let labels = b.ring_labels();
        assert_eq!(labels[0], "Ctrl+Alt+M");
        // "none" shows as an empty slot, and so does a slot this All apps
        // leaves out.
        assert_eq!(labels[2], "");
        assert_eq!(labels[1], "");
        // Haptics off for the ring: no ticks.
        assert_eq!(
            b.edge(Pressed(GESTURE)),
            [Output::ShowRing(labels), Output::PinRing]
        );
        assert_eq!(b.ring_hover(6), []);
        // A slot bound to the ring itself just closes it.
        assert_eq!(b.ring_pick(Some(6)), []);
        assert!(!b.ring_open());
    }

    #[test]
    fn switching_profile_closes_an_open_ring() {
        let c = config("");
        let mut b = Buttons::new(&c, ALL_APPS);
        b.edge(Pressed(HAPTIC_PANEL));
        assert_eq!(
            b.set_profile(&c, ALL_APPS),
            [Output::HighlightRing(None), Output::HideRing]
        );
        assert_eq!(b.edge(Released(HAPTIC_PANEL)), []);
        assert_eq!(b.ring_pick(Some(0)), []);
    }

    #[test]
    fn dpi_cycle_wraps() {
        assert_eq!(next_dpi(400), 800);
        assert_eq!(next_dpi(1600), 3200);
        assert_eq!(next_dpi(1700), 3200);
        assert_eq!(next_dpi(4000), 800);
        assert_eq!(next_dpi(8000), 800);
    }

    #[test]
    fn divert_changes_only_touch_what_differs() {
        let have = BTreeMap::from([(GESTURE, true), (BACK, false), (FORWARD, false)]);
        let want = BTreeMap::from([(GESTURE, true), (BACK, true), (HAPTIC_PANEL, false)]);
        let (undivert, divert) = divert_changes(&have, &want);
        assert_eq!(undivert, [FORWARD]);
        assert_eq!(divert, [(BACK, true), (HAPTIC_PANEL, false)]);
        assert_eq!(divert_changes(&want, &want), (vec![], vec![]));
    }
}
