//! Gestures: hold the gesture button and move the mouse.
//!
//! While the gesture button is held, the mouse sends its movement to
//! HeyMouse instead of moving the pointer (raw XY, see the `hidpp` crate).
//! [`GestureTracker`] adds that movement up and decides what it was:
//!
//! - a **swipe** up, down, left or right, as soon as the mouse has moved
//!   [`threshold`](GestureSettings::threshold) counts in a clear direction.
//!   It fires while the button is still held, so it feels immediate, and
//!   only once per hold;
//! - a **tap**, when the button comes up having moved no more than the
//!   [`dead_zone`](GestureSettings::dead_zone);
//! - **nothing**, when the movement was too long to be a tap but too short
//!   or too diagonal to be a swipe. Doing nothing is safer than guessing.
//!
//! Distances are in the mouse's own counts, which depend on its DPI. The
//! defaults suit the 1000 to 4000 DPI most people use.

use crate::action::Action;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SwipeDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gesture {
    Tap,
    Swipe(SwipeDirection),
}

/// How far the mouse must move, and how straight, for each gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GestureSettings {
    /// The most the mouse may move, in counts from where the button went
    /// down, for a release to count as a tap.
    pub dead_zone: u32,
    /// How far the mouse must move, in counts, for a swipe. Always more than
    /// the dead zone.
    pub threshold: u32,
    /// How much longer the main direction must be than the other, in tenths.
    /// 15 means 1.5 times, which accepts paths up to about 34 degrees off
    /// straight. Never below 10, where every path would have a direction.
    pub straightness: u32,
}

impl Default for GestureSettings {
    fn default() -> Self {
        GestureSettings {
            dead_zone: 30,
            threshold: 120,
            straightness: 15,
        }
    }
}

impl GestureSettings {
    /// Settings that make sense: the threshold above the dead zone, and a
    /// straightness of at least 1.0. Values out of range are moved into it.
    pub fn sanitized(self) -> Self {
        let dead_zone = self.dead_zone.min(10_000);
        GestureSettings {
            dead_zone,
            threshold: self.threshold.clamp(dead_zone + 1, 20_000),
            straightness: self.straightness.clamp(10, 100),
        }
    }
}

/// Adds up gesture movement for one hold of the gesture button.
#[derive(Debug)]
pub struct GestureTracker {
    settings: GestureSettings,
    held: bool,
    dx: i64,
    dy: i64,
    swiped: bool,
}

impl GestureTracker {
    pub fn new(settings: GestureSettings) -> Self {
        GestureTracker {
            settings: settings.sanitized(),
            held: false,
            dx: 0,
            dy: 0,
            swiped: false,
        }
    }

    pub fn settings(&self) -> GestureSettings {
        self.settings
    }

    /// The gesture button went down.
    pub fn press(&mut self) {
        self.held = true;
        self.dx = 0;
        self.dy = 0;
        self.swiped = false;
    }

    /// The mouse moved while the button is held. Returns a swipe the first
    /// time the movement is long and straight enough, and `None` otherwise.
    /// Movement while the button isn't held is ignored.
    pub fn motion(&mut self, dx: i16, dy: i16) -> Option<Gesture> {
        if !self.held || self.swiped {
            return None;
        }
        // Clamped so even an endless hold can't overflow the sums below.
        const LIMIT: i64 = 1 << 30;
        self.dx = (self.dx + i64::from(dx)).clamp(-LIMIT, LIMIT);
        self.dy = (self.dy + i64::from(dy)).clamp(-LIMIT, LIMIT);
        let t = i64::from(self.settings.threshold);
        if self.dx * self.dx + self.dy * self.dy < t * t {
            return None;
        }
        let direction = self.direction()?;
        self.swiped = true;
        Some(Gesture::Swipe(direction))
    }

    /// The gesture button came up. Returns a tap if the mouse stayed inside
    /// the dead zone and no swipe fired.
    pub fn release(&mut self) -> Option<Gesture> {
        if !self.held {
            return None;
        }
        self.held = false;
        if self.swiped {
            return None;
        }
        let d = i64::from(self.settings.dead_zone);
        (self.dx * self.dx + self.dy * self.dy <= d * d).then_some(Gesture::Tap)
    }

    /// Forgets the current hold, for when the mouse disconnects.
    pub fn cancel(&mut self) {
        self.held = false;
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    /// The direction of the movement so far, if it is straight enough.
    /// Mouse Y grows downwards, so negative Y is up.
    fn direction(&self) -> Option<SwipeDirection> {
        let (ax, ay) = (self.dx.abs(), self.dy.abs());
        let s = i64::from(self.settings.straightness);
        if ax * 10 >= ay * s {
            Some(if self.dx > 0 {
                SwipeDirection::Right
            } else {
                SwipeDirection::Left
            })
        } else if ay * 10 >= ax * s {
            Some(if self.dy > 0 {
                SwipeDirection::Down
            } else {
                SwipeDirection::Up
            })
        } else {
            None
        }
    }
}

/// What each gesture does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GestureActions {
    pub tap: Action,
    pub up: Action,
    pub down: Action,
    pub left: Action,
    pub right: Action,
}

impl Default for GestureActions {
    /// Like Logitech's defaults on GNOME: tap for the overview, left and
    /// right to change workspace, up to maximise the window and down to
    /// restore it.
    fn default() -> Self {
        let a = |s: &str| s.parse::<Action>().expect("default actions parse");
        GestureActions {
            tap: a("key:Super"),
            up: a("key:Super+Up"),
            down: a("key:Super+Down"),
            left: a("key:Ctrl+Alt+Left"),
            right: a("key:Ctrl+Alt+Right"),
        }
    }
}

impl GestureActions {
    pub fn for_gesture(&self, gesture: Gesture) -> &Action {
        match gesture {
            Gesture::Tap => &self.tap,
            Gesture::Swipe(SwipeDirection::Up) => &self.up,
            Gesture::Swipe(SwipeDirection::Down) => &self.down,
            Gesture::Swipe(SwipeDirection::Left) => &self.left,
            Gesture::Swipe(SwipeDirection::Right) => &self.right,
        }
    }

    pub fn set(&mut self, gesture: Gesture, action: Action) {
        let slot = match gesture {
            Gesture::Tap => &mut self.tap,
            Gesture::Swipe(SwipeDirection::Up) => &mut self.up,
            Gesture::Swipe(SwipeDirection::Down) => &mut self.down,
            Gesture::Swipe(SwipeDirection::Left) => &mut self.left,
            Gesture::Swipe(SwipeDirection::Right) => &mut self.right,
        };
        *slot = action;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Movement as the mouse sends it: many small reports with a little
    /// sideways wobble, like a hand moving a real mouse. These are made up
    /// to look like real reports, not recorded from a mouse.
    fn stroke(total_dx: i32, total_dy: i32, steps: i32) -> Vec<(i16, i16)> {
        let mut out = Vec::new();
        let (mut sx, mut sy) = (0, 0);
        for i in 1..=steps {
            let wobble = if i % 2 == 0 { 2 } else { -2 };
            let x = total_dx * i / steps;
            let y = total_dy * i / steps;
            let (wx, wy) = if total_dx.abs() >= total_dy.abs() {
                (0, wobble)
            } else {
                (wobble, 0)
            };
            out.push(((x - sx + wx) as i16, (y - sy + wy) as i16));
            sx = x + wx;
            sy = y + wy;
        }
        out
    }

    fn run(t: &mut GestureTracker, moves: &[(i16, i16)]) -> Vec<Gesture> {
        let mut got = Vec::new();
        t.press();
        for &(dx, dy) in moves {
            got.extend(t.motion(dx, dy));
        }
        got.extend(t.release());
        got
    }

    fn tracker() -> GestureTracker {
        GestureTracker::new(GestureSettings::default())
    }

    #[test]
    fn still_press_is_a_tap() {
        assert_eq!(run(&mut tracker(), &[]), [Gesture::Tap]);
        // A little hand jitter is still a tap.
        assert_eq!(
            run(&mut tracker(), &[(3, -2), (-4, 1), (5, 6), (-2, -3)]),
            [Gesture::Tap]
        );
    }

    #[test]
    fn four_swipes() {
        use SwipeDirection::*;
        for (dx, dy, dir) in [
            (0, -300, Up),
            (0, 300, Down),
            (-300, 0, Left),
            (300, 0, Right),
        ] {
            assert_eq!(
                run(&mut tracker(), &stroke(dx, dy, 25)),
                [Gesture::Swipe(dir)],
                "{dir:?}"
            );
        }
    }

    #[test]
    fn swipe_fires_once_before_release() {
        let mut t = tracker();
        t.press();
        let moves = stroke(400, 0, 40);
        let mut fired_at = None;
        for (i, &(dx, dy)) in moves.iter().enumerate() {
            if let Some(g) = t.motion(dx, dy) {
                assert!(fired_at.is_none(), "fired twice");
                assert_eq!(g, Gesture::Swipe(SwipeDirection::Right));
                fired_at = Some(i);
            }
        }
        // 120 of 400 counts is about the 12th of 40 steps.
        let i = fired_at.expect("swipe fired");
        assert!((10..=13).contains(&i), "fired at step {i}");
        // Releasing after a swipe is not also a tap.
        assert_eq!(t.release(), None);
    }

    #[test]
    fn slightly_tilted_swipes_still_count() {
        // About 25 degrees off horizontal.
        assert_eq!(
            run(&mut tracker(), &stroke(300, 140, 25)),
            [Gesture::Swipe(SwipeDirection::Right)]
        );
        // About 25 degrees off vertical, going up.
        assert_eq!(
            run(&mut tracker(), &stroke(-140, -300, 25)),
            [Gesture::Swipe(SwipeDirection::Up)]
        );
    }

    #[test]
    fn diagonal_does_nothing() {
        assert_eq!(run(&mut tracker(), &stroke(200, 200, 20)), []);
        assert_eq!(run(&mut tracker(), &stroke(-200, 190, 20)), []);
    }

    #[test]
    fn between_dead_zone_and_threshold_does_nothing() {
        assert_eq!(run(&mut tracker(), &stroke(80, 0, 10)), []);
    }

    #[test]
    fn diagonal_start_that_straightens_out_still_swipes() {
        let mut moves = stroke(90, 90, 9);
        moves.extend(stroke(250, 0, 20));
        assert_eq!(
            run(&mut tracker(), &moves),
            [Gesture::Swipe(SwipeDirection::Right)]
        );
    }

    #[test]
    fn movement_without_press_is_ignored() {
        let mut t = tracker();
        assert_eq!(t.motion(500, 0), None);
        assert_eq!(t.release(), None);
    }

    #[test]
    fn each_hold_starts_fresh() {
        let mut t = tracker();
        assert_eq!(run(&mut t, &stroke(0, 300, 20)).len(), 1);
        assert_eq!(run(&mut t, &[]), [Gesture::Tap]);
        assert_eq!(run(&mut t, &stroke(-300, 0, 20)).len(), 1);
    }

    #[test]
    fn cancel_drops_the_hold() {
        let mut t = tracker();
        t.press();
        t.cancel();
        assert!(!t.is_held());
        assert_eq!(t.release(), None);
    }

    #[test]
    fn extreme_movement_does_not_overflow() {
        let mut t = tracker();
        t.press();
        let mut fired = 0;
        for _ in 0..10_000 {
            fired += usize::from(t.motion(i16::MAX, i16::MIN).is_some());
        }
        assert_eq!(fired, 0, "a perfect diagonal never swipes");
        t.release();
    }

    #[test]
    fn settings_are_sanitized() {
        let s = GestureSettings {
            dead_zone: 200,
            threshold: 50,
            straightness: 3,
        }
        .sanitized();
        assert_eq!(s.threshold, 201);
        assert_eq!(s.straightness, 10);
        assert_eq!(
            GestureSettings::default().sanitized(),
            GestureSettings::default()
        );
    }

    #[test]
    fn actions_by_gesture() {
        let mut a = GestureActions::default();
        assert_eq!(a.for_gesture(Gesture::Tap).to_string(), "key:Super");
        a.set(
            Gesture::Swipe(SwipeDirection::Left),
            "media:previous".parse().unwrap(),
        );
        assert_eq!(
            a.for_gesture(Gesture::Swipe(SwipeDirection::Left))
                .to_string(),
            "media:previous"
        );
    }
}
