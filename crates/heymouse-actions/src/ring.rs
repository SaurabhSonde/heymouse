//! The action ring: hold a button, flick toward one of eight slots, let go.
//!
//! While the ring's button is held, the mouse sends its movement to
//! HeyMouse instead of moving the pointer (raw XY, as for gestures).
//! [`RingTracker`] adds that movement up into a point around the ring's
//! centre and says which slot the point is on:
//!
//! - Near the centre, inside the **dead zone**, no slot is picked. Letting
//!   go there cancels the ring, so opening it by mistake does nothing.
//! - Further out, the slot is the one whose direction is closest, with
//!   slot 0 straight up and the rest clockwise, 45 degrees apart.
//! - A picked slot is **kept** until the point is clearly past its edge
//!   ([`RingSettings::hysteresis`] degrees), and the dead zone is a little
//!   smaller once a slot is picked, so a shaky hand on a boundary doesn't
//!   flip between two slots and buzz the haptic motor over and over.
//! - The point never goes further out than [`RingSettings::reach`], so
//!   moving back toward the centre takes effect at once however far the
//!   hand went first.
//!
//! These rules match the ring demo on the HeyMouse landing page. Distances
//! are in the mouse's own counts; the defaults suit 1000 to 4000 DPI.

/// How the ring picks a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingSettings {
    /// Counts from the centre before a slot is picked.
    pub dead_zone: u32,
    /// The dead zone once a slot is picked. Smaller, so the pick doesn't
    /// flicker on and off at the edge.
    pub keep_zone: u32,
    /// How far past a slot's edge, in degrees, the point must go before
    /// another slot is picked.
    pub hysteresis: u32,
    /// The furthest the point goes from the centre, in counts.
    pub reach: u32,
}

impl Default for RingSettings {
    fn default() -> Self {
        RingSettings {
            dead_zone: 60,
            keep_zone: 50,
            hysteresis: 6,
            reach: 300,
        }
    }
}

impl RingSettings {
    /// Settings that make sense: the keep zone no bigger than the dead
    /// zone, the reach beyond the dead zone, and hysteresis below half a
    /// slot so every slot can still be reached.
    pub fn sanitized(self) -> Self {
        let dead_zone = self.dead_zone.clamp(1, 10_000);
        RingSettings {
            dead_zone,
            keep_zone: self.keep_zone.min(dead_zone),
            hysteresis: self.hysteresis.min(20),
            reach: self.reach.clamp(dead_zone + 1, 20_000),
        }
    }
}

/// The number of slots on the ring.
pub const RING_SLOTS: usize = 8;

/// Degrees between slots.
const STEP: f64 = 360.0 / RING_SLOTS as f64;

/// Follows the pointer for one opening of the ring.
#[derive(Debug)]
pub struct RingTracker {
    settings: RingSettings,
    open: bool,
    x: f64,
    y: f64,
    slot: Option<usize>,
}

impl RingTracker {
    pub fn new(settings: RingSettings) -> Self {
        RingTracker {
            settings: settings.sanitized(),
            open: false,
            x: 0.0,
            y: 0.0,
            slot: None,
        }
    }

    pub fn settings(&self) -> RingSettings {
        self.settings
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The slot picked now, if any.
    pub fn slot(&self) -> Option<usize> {
        self.slot
    }

    /// The ring's button went down: start at the centre with nothing
    /// picked.
    pub fn open(&mut self) {
        self.open = true;
        self.x = 0.0;
        self.y = 0.0;
        self.slot = None;
    }

    /// The mouse moved. Returns the new pick when it changes, including
    /// `Some(None)` when the point goes back to the centre. Movement while
    /// the ring is closed is ignored.
    pub fn motion(&mut self, dx: i16, dy: i16) -> Option<Option<usize>> {
        if !self.open {
            return None;
        }
        self.x += f64::from(dx);
        self.y += f64::from(dy);
        // Pull the point back onto the edge of the reach.
        let reach = f64::from(self.settings.reach);
        let dist = self.x.hypot(self.y);
        if dist > reach {
            self.x *= reach / dist;
            self.y *= reach / dist;
        }
        let next = self.pick();
        if next == self.slot {
            return None;
        }
        self.slot = next;
        Some(next)
    }

    fn pick(&self) -> Option<usize> {
        let dist = self.x.hypot(self.y);
        let zone = match self.slot {
            Some(_) => self.settings.keep_zone,
            None => self.settings.dead_zone,
        };
        if dist < f64::from(zone) {
            return None;
        }
        // Screen-style axes: y grows downward. 0 degrees is straight up,
        // and angles grow clockwise.
        let angle = (self.x.atan2(-self.y).to_degrees() + 360.0) % 360.0;
        if let Some(cur) = self.slot {
            if off_by(angle, cur as f64 * STEP) <= STEP / 2.0 + f64::from(self.settings.hysteresis)
            {
                return Some(cur);
            }
        }
        // Truncation is the floor here: the value is never negative.
        Some((((angle + STEP / 2.0) % 360.0) / STEP) as usize % RING_SLOTS)
    }

    /// The button came up. Returns the slot to run, or `None` when the
    /// ring was let go at the centre, which cancels it.
    pub fn release(&mut self) -> Option<usize> {
        let slot = if self.open { self.slot } else { None };
        self.cancel();
        slot
    }

    /// Closes the ring without picking anything.
    pub fn cancel(&mut self) {
        self.open = false;
        self.x = 0.0;
        self.y = 0.0;
        self.slot = None;
    }
}

/// How far apart two angles are, the short way round, in degrees.
fn off_by(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracker() -> RingTracker {
        let mut t = RingTracker::new(RingSettings::default());
        t.open();
        t
    }

    /// Moves in `steps` small steps, returning every change of pick.
    fn walk(t: &mut RingTracker, dx: i16, dy: i16, steps: usize) -> Vec<Option<usize>> {
        (0..steps).filter_map(|_| t.motion(dx, dy)).collect()
    }

    #[test]
    fn each_direction_picks_its_slot() {
        // Clockwise from straight up, in screen axes (y down).
        let dirs: [(i16, i16); 8] = [
            (0, -10),
            (7, -7),
            (10, 0),
            (7, 7),
            (0, 10),
            (-7, 7),
            (-10, 0),
            (-7, -7),
        ];
        for (want, (dx, dy)) in dirs.into_iter().enumerate() {
            let mut t = tracker();
            walk(&mut t, dx, dy, 20);
            assert_eq!(t.slot(), Some(want), "direction {dx},{dy}");
            assert_eq!(t.release(), Some(want));
        }
    }

    #[test]
    fn a_small_movement_picks_nothing_and_cancels() {
        let mut t = tracker();
        assert!(walk(&mut t, 5, -5, 5).is_empty());
        assert_eq!(t.slot(), None);
        assert_eq!(t.release(), None);
        assert!(!t.is_open());
    }

    #[test]
    fn going_back_to_the_centre_cancels() {
        let mut t = tracker();
        assert_eq!(walk(&mut t, 0, -10, 10), [Some(0)]);
        // Far out first: the reach keeps the way back short.
        walk(&mut t, 0, -100, 50);
        assert_eq!(walk(&mut t, 0, 10, 30), [None]);
        assert_eq!(t.release(), None);
    }

    #[test]
    fn a_shaky_hand_on_an_edge_keeps_the_slot() {
        let mut t = tracker();
        // Out to 100 counts straight up.
        walk(&mut t, 0, -10, 10);
        assert_eq!(t.slot(), Some(0));
        // Swing right to just past the edge at 22.5 degrees, but within
        // the 6 degree allowance (about 25 degrees), and wobble there.
        // tan(25 deg) * 100 is about 46.
        let mut changes = Vec::new();
        for _ in 0..4 {
            changes.extend(t.motion(46, 0));
            changes.extend(t.motion(-6, 0));
            changes.extend(t.motion(6, 0));
            changes.extend(t.motion(-46, 0));
        }
        assert!(changes.is_empty(), "flickered: {changes:?}");
        // Well past the edge, the next slot takes over, once.
        assert_eq!(walk(&mut t, 10, 0, 10), [Some(1)]);
    }

    #[test]
    fn the_pick_wraps_the_short_way_between_last_and_first() {
        let mut t = tracker();
        walk(&mut t, -7, -7, 20);
        assert_eq!(t.slot(), Some(7));
        // From up-left round to straight up: one change, to slot 0.
        let changes = walk(&mut t, 10, 0, 21);
        assert_eq!(changes, [Some(0)]);
    }

    #[test]
    fn the_keep_zone_is_smaller_than_the_dead_zone() {
        let mut t = tracker();
        assert_eq!(walk(&mut t, 0, -1, 59), []);
        assert_eq!(walk(&mut t, 0, -1, 1), [Some(0)]);
        // Back to 55 counts: still picked.
        assert_eq!(walk(&mut t, 0, 1, 5), []);
        // Below 50: let go.
        assert_eq!(walk(&mut t, 0, 1, 6), [None]);
    }

    #[test]
    fn movement_while_closed_is_ignored() {
        let mut t = RingTracker::new(RingSettings::default());
        assert_eq!(t.motion(0, -500), None);
        assert_eq!(t.release(), None);
        t.open();
        walk(&mut t, 0, -10, 10);
        t.cancel();
        assert_eq!(t.motion(0, -500), None);
        assert_eq!(t.release(), None);
    }

    #[test]
    fn huge_movements_stay_in_reach() {
        let mut t = tracker();
        for _ in 0..10_000 {
            t.motion(i16::MAX, i16::MAX);
        }
        assert_eq!(t.slot(), Some(3));
        // One step back toward the centre from the edge of the reach.
        assert_eq!(walk(&mut t, i16::MIN, i16::MIN, 1), [Some(7)]);
    }

    #[test]
    fn settings_are_kept_sensible() {
        let s = RingSettings {
            dead_zone: 0,
            keep_zone: 500,
            hysteresis: 90,
            reach: 0,
        }
        .sanitized();
        assert_eq!(s.dead_zone, 1);
        assert_eq!(s.keep_zone, 1);
        assert_eq!(s.hysteresis, 20);
        assert_eq!(s.reach, 2);
    }
}
