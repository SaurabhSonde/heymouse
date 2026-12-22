//! The mouse's ordinary input reports: clicks and wheel turns as the
//! kernel gets them, read only so the app can light up the control you
//! touch.
//!
//! A mouse connected directly (over Bluetooth) sends these reports on the
//! same hidraw node as HID++, so the service sees them anyway. Reading a
//! hidraw node never takes reports away from the kernel: the buttons keep
//! doing exactly what they did, and nothing here sends anything to the
//! mouse.
//!
//! Where the fields sit comes from the node's report descriptor, so this
//! works for any mouse that describes its buttons and wheels the standard
//! way.

use std::time::{Duration, Instant};

/// Left click's control id in the reprogrammable controls feature (0x1B04).
/// HeyMouse never diverts it; it is only reported for the app.
pub const LEFT: u16 = 0x0050;
/// Not real control ids: what `ButtonPressed` reports while the main wheel
/// or the thumb wheel turns. Real control ids stay well below these.
pub const WHEEL_TURN: u16 = 0xF001;
pub const THUMB_WHEEL_TURN: u16 = 0xF002;

/// Buttons 1 to 5 of the standard report, as control ids: left, right,
/// middle, back, forward.
const BUTTON_CIDS: [u16; 5] = [LEFT, 0x0051, 0x0052, 0x0053, 0x0056];

/// A wheel counts as still turning until it has been still this long.
pub const TURN_HOLD: Duration = Duration::from_millis(220);

/// One field of an input report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Field {
    /// Bit offset after the report ID byte.
    offset: u32,
    size: u32,
}

/// Where a mouse's clicks and wheels sit in its input report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The report ID, or `None` when the descriptor uses none.
    pub report_id: Option<u8>,
    /// Buttons 1 to 5, where the descriptor has them.
    buttons: [Option<Field>; 5],
    wheel: Option<Field>,
    pan: Option<Field>,
}

impl Layout {
    /// Finds the input report with the mouse's buttons in a HID report
    /// descriptor. `None` when no report has button 1.
    pub fn from_descriptor(desc: &[u8]) -> Option<Layout> {
        let mut layouts: Vec<Layout> = Vec::new();
        let mut uses_ids = false;

        #[derive(Clone, Copy, Default)]
        struct Globals {
            page: u32,
            report_id: u8,
            report_size: u32,
            report_count: u32,
        }
        let mut g = Globals::default();
        let mut stack: Vec<Globals> = Vec::new();
        // Local items, cleared after each main item.
        let mut usages: Vec<u32> = Vec::new();
        let mut usage_min: Option<u32> = None;
        let mut usage_max: Option<u32> = None;
        // Bits used so far in each input report.
        let mut offsets: Vec<(u8, u32)> = Vec::new();

        let mut i = 0;
        while i < desc.len() {
            let prefix = desc[i];
            if prefix == 0xFE {
                let size = usize::from(*desc.get(i + 1).unwrap_or(&0));
                i += 3 + size;
                continue;
            }
            let size = match prefix & 0x03 {
                3 => 4,
                n => usize::from(n),
            };
            let data = desc.get(i + 1..i + 1 + size).unwrap_or(&[]);
            let value = data
                .iter()
                .rev()
                .fold(0u32, |acc, &b| (acc << 8) | u32::from(b));
            // A 4-byte usage carries its own page in the top half.
            let full = |v: u32| if size == 4 { v } else { (g.page << 16) | v };
            match prefix & 0xFC {
                // Input
                0x80 => {
                    let at = match offsets.iter_mut().find(|(r, _)| *r == g.report_id) {
                        Some((_, b)) => b,
                        None => {
                            offsets.push((g.report_id, 0));
                            &mut offsets.last_mut().expect("just pushed").1
                        }
                    };
                    let start = *at;
                    *at = at.saturating_add(g.report_size.saturating_mul(g.report_count));
                    let constant = value & 0x01 != 0;
                    let variable = value & 0x02 != 0;
                    if !constant && variable {
                        for n in 0..g.report_count {
                            let usage = if !usages.is_empty() {
                                usages[(n as usize).min(usages.len() - 1)]
                            } else if let (Some(lo), Some(hi)) = (usage_min, usage_max) {
                                let u = lo.saturating_add(n);
                                if u > hi {
                                    break;
                                }
                                u
                            } else {
                                break;
                            };
                            let field = Field {
                                offset: start + n * g.report_size,
                                size: g.report_size,
                            };
                            let layout = match layouts
                                .iter_mut()
                                .find(|l| l.report_id == Some(g.report_id))
                            {
                                Some(l) => l,
                                None => {
                                    layouts.push(Layout {
                                        report_id: Some(g.report_id),
                                        buttons: [None; 5],
                                        wheel: None,
                                        pan: None,
                                    });
                                    layouts.last_mut().expect("just pushed")
                                }
                            };
                            match (usage >> 16, usage & 0xFFFF) {
                                (0x09, b @ 1..=5) => layout.buttons[b as usize - 1] = Some(field),
                                (0x01, 0x38) => layout.wheel = Some(field),
                                (0x0C, 0x238) => layout.pan = Some(field),
                                _ => {}
                            }
                        }
                    }
                }
                // Output, Feature, Collection, End Collection: only clear
                // the local items.
                0x90 | 0xB0 | 0xA0 | 0xC0 => {}
                // Usage Page, Report Size, Report ID, Report Count
                0x04 => g.page = value,
                0x74 => g.report_size = value,
                0x84 => {
                    g.report_id = u8::try_from(value).unwrap_or(0);
                    uses_ids = true;
                }
                0x94 => g.report_count = value,
                0xA4 => stack.push(g),
                0xB4 => g = stack.pop().unwrap_or_default(),
                // Usage, Usage Minimum, Usage Maximum
                0x08 => usages.push(full(value)),
                0x18 => usage_min = Some(full(value)),
                0x28 => usage_max = Some(full(value)),
                _ => {}
            }
            if matches!(prefix & 0x0C, 0x00) {
                usages.clear();
                usage_min = None;
                usage_max = None;
            }
            i += 1 + size;
        }
        let mut layout = layouts.into_iter().find(|l| l.buttons[0].is_some())?;
        if !uses_ids {
            layout.report_id = None;
        }
        Some(layout)
    }

    /// Reads one report: which of buttons 1 to 5 are down, and how far
    /// each wheel turned. `None` for any other report.
    pub fn read(&self, report: &[u8]) -> Option<Sample> {
        let body = match self.report_id {
            Some(id) => report.strip_prefix(&[id])?,
            None => report,
        };
        let mut buttons = 0u8;
        for (n, f) in self.buttons.iter().enumerate() {
            if f.is_some_and(|f| bits(body, f) != 0) {
                buttons |= 1 << n;
            }
        }
        let turned = |f: Option<Field>| f.is_some_and(|f| bits(body, f) != 0);
        Some(Sample {
            buttons,
            wheel: turned(self.wheel),
            pan: turned(self.pan),
        })
    }

    /// A line for the service log.
    pub fn describe(&self) -> String {
        let id = self
            .report_id
            .map_or_else(|| "without an ID".to_string(), |id| format!("0x{id:02X}"));
        let buttons = self.buttons.iter().filter(|b| b.is_some()).count();
        format!(
            "input report {id}: {buttons} of 5 buttons, wheel {}, thumb wheel {}",
            if self.wheel.is_some() { "yes" } else { "no" },
            if self.pan.is_some() { "yes" } else { "no" },
        )
    }
}

/// `size` bits at bit `offset`, little-endian, as the HID spec lays them
/// out. Zero where the report is too short.
fn bits(body: &[u8], f: Field) -> u32 {
    let mut out = 0u32;
    for k in 0..f.size.min(32) {
        let bit = f.offset + k;
        let byte = body.get((bit / 8) as usize).copied().unwrap_or(0);
        if byte >> (bit % 8) & 1 != 0 {
            out |= 1 << k;
        }
    }
    out
}

/// What one report says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sample {
    /// Bit 0 is button 1 (left), up to bit 4, button 5 (forward).
    pub buttons: u8,
    pub wheel: bool,
    pub pan: bool,
}

/// Turns reports into presses and releases for the app, one mouse at a
/// time.
#[derive(Debug)]
pub struct Watch {
    layout: Layout,
    held: u8,
    wheel_until: Option<Instant>,
    pan_until: Option<Instant>,
}

impl Watch {
    pub fn new(layout: Layout) -> Self {
        Watch {
            layout,
            held: 0,
            wheel_until: None,
            pan_until: None,
        }
    }

    /// Reads a report. Returns the control ids that went down or up, or
    /// `None` when the report isn't this mouse's ordinary report.
    pub fn report(&mut self, report: &[u8], now: Instant) -> Option<Vec<(u16, bool)>> {
        let s = self.layout.read(report)?;
        let mut out = Vec::new();
        let changed = s.buttons ^ self.held;
        for (n, cid) in BUTTON_CIDS.iter().enumerate() {
            if changed & (1 << n) != 0 {
                out.push((*cid, s.buttons & (1 << n) != 0));
            }
        }
        self.held = s.buttons;
        let mut turn = |turned: bool, until: &mut Option<Instant>, cid: u16| {
            if turned {
                if until.is_none() {
                    out.push((cid, true));
                }
                *until = Some(now + TURN_HOLD);
            }
        };
        turn(s.wheel, &mut self.wheel_until, WHEEL_TURN);
        turn(s.pan, &mut self.pan_until, THUMB_WHEEL_TURN);
        Some(out)
    }

    /// A wheel the service scrolls for turned, so the kernel's report
    /// never came: lights it the same way. `thumb` picks the thumb wheel.
    pub fn turned(&mut self, thumb: bool, now: Instant) -> Vec<(u16, bool)> {
        let (until, cid) = if thumb {
            (&mut self.pan_until, THUMB_WHEEL_TURN)
        } else {
            (&mut self.wheel_until, WHEEL_TURN)
        };
        let lit = until.is_none();
        *until = Some(now + TURN_HOLD);
        if lit {
            vec![(cid, true)]
        } else {
            Vec::new()
        }
    }

    /// Wheels that have been still long enough, as releases.
    pub fn settle(&mut self, now: Instant) -> Vec<(u16, bool)> {
        let mut out = Vec::new();
        for (until, cid) in [
            (&mut self.wheel_until, WHEEL_TURN),
            (&mut self.pan_until, THUMB_WHEEL_TURN),
        ] {
            if until.is_some_and(|t| now >= t) {
                *until = None;
                out.push((cid, false));
            }
        }
        out
    }

    /// Everything still down or turning, as releases, for when the mouse
    /// goes away.
    pub fn release_all(&mut self) -> Vec<(u16, bool)> {
        let mut out: Vec<(u16, bool)> = BUTTON_CIDS
            .iter()
            .enumerate()
            .filter(|(n, _)| self.held & (1 << n) != 0)
            .map(|(_, cid)| (*cid, false))
            .collect();
        self.held = 0;
        if self.wheel_until.take().is_some() {
            out.push((WHEEL_TURN, false));
        }
        if self.pan_until.take().is_some() {
            out.push((THUMB_WHEEL_TURN, false));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Bluetooth mouse's descriptor in the usual shape: HID++ reports
    /// beside a mouse report 0x02 with 16 buttons, 12-bit X and Y, then a
    /// wheel and AC Pan.
    const BT_MOUSE: &[u8] = &[
        0x05, 0x01, // Usage Page (Generic Desktop)
        0x09, 0x02, // Usage (Mouse)
        0xA1, 0x01, // Collection (Application)
        0x85, 0x02, //   Report ID (2)
        0x09, 0x01, //   Usage (Pointer)
        0xA1, 0x00, //   Collection (Physical)
        0x05, 0x09, //     Usage Page (Button)
        0x19, 0x01, //     Usage Minimum (1)
        0x29, 0x10, //     Usage Maximum (16)
        0x15, 0x00, //     Logical Minimum (0)
        0x25, 0x01, //     Logical Maximum (1)
        0x95, 0x10, //     Report Count (16)
        0x75, 0x01, //     Report Size (1)
        0x81, 0x02, //     Input (Data, Var, Abs)
        0x05, 0x01, //     Usage Page (Generic Desktop)
        0x16, 0x01, 0xF8, // Logical Minimum (-2047)
        0x26, 0xFF, 0x07, // Logical Maximum (2047)
        0x75, 0x0C, //     Report Size (12)
        0x95, 0x02, //     Report Count (2)
        0x09, 0x30, //     Usage (X)
        0x09, 0x31, //     Usage (Y)
        0x81, 0x06, //     Input (Data, Var, Rel)
        0x15, 0x81, //     Logical Minimum (-127)
        0x25, 0x7F, //     Logical Maximum (127)
        0x75, 0x08, //     Report Size (8)
        0x95, 0x01, //     Report Count (1)
        0x09, 0x38, //     Usage (Wheel)
        0x81, 0x06, //     Input (Data, Var, Rel)
        0x05, 0x0C, //     Usage Page (Consumer)
        0x0A, 0x38, 0x02, // Usage (AC Pan)
        0x95, 0x01, //     Report Count (1)
        0x81, 0x06, //     Input (Data, Var, Rel)
        0xC0, //   End Collection
        0xC0, // End Collection
        // HID++ long report, vendor page.
        0x06, 0x43, 0xFF, // Usage Page (0xFF43)
        0x0A, 0x02, 0x02, // Usage (0x0202)
        0xA1, 0x01, // Collection (Application)
        0x85, 0x11, //   Report ID (0x11)
        0x75, 0x08, //   Report Size (8)
        0x95, 0x13, //   Report Count (19)
        0x15, 0x00, //   Logical Minimum (0)
        0x26, 0xFF, 0x00, // Logical Maximum (255)
        0x09, 0x02, //   Usage (2)
        0x81, 0x00, //   Input (Data, Array)
        0xC0, // End Collection
    ];

    /// Report 0x02: buttons (2 bytes), X and Y (3 bytes), wheel, pan.
    fn report(buttons: u16, wheel: i8, pan: i8) -> Vec<u8> {
        let b = buttons.to_le_bytes();
        vec![0x02, b[0], b[1], 0x05, 0x00, 0x00, wheel as u8, pan as u8]
    }

    #[test]
    fn finds_the_mouse_report() {
        let l = Layout::from_descriptor(BT_MOUSE).unwrap();
        assert_eq!(l.report_id, Some(0x02));
        assert!(l.buttons.iter().all(Option::is_some));
        assert_eq!(
            l.wheel,
            Some(Field {
                offset: 40,
                size: 8
            })
        );
        assert_eq!(
            l.pan,
            Some(Field {
                offset: 48,
                size: 8
            })
        );
        assert_eq!(
            l.describe(),
            "input report 0x02: 5 of 5 buttons, wheel yes, thumb wheel yes"
        );
    }

    #[test]
    fn reads_buttons_and_wheels() {
        let l = Layout::from_descriptor(BT_MOUSE).unwrap();
        assert_eq!(l.read(&report(0, 0, 0)).unwrap(), Sample::default());
        let s = l.read(&report(0b10001, -1, 0)).unwrap();
        assert_eq!(s.buttons, 0b10001);
        assert!(s.wheel && !s.pan);
        assert!(l.read(&report(0, 0, 3)).unwrap().pan);
        // HID++ and other reports aren't the mouse report.
        assert_eq!(l.read(&[0x11, 0xFF, 0x00]), None);
    }

    #[test]
    fn presses_and_releases() {
        let l = Layout::from_descriptor(BT_MOUSE).unwrap();
        let mut w = Watch::new(l);
        let t = Instant::now();
        assert_eq!(w.report(&report(1, 0, 0), t).unwrap(), [(LEFT, true)]);
        // Holding left and pressing back.
        assert_eq!(
            w.report(&report(0b1001, 0, 0), t).unwrap(),
            [(0x0053, true)]
        );
        assert_eq!(
            w.report(&report(0, 0, 0), t).unwrap(),
            [(LEFT, false), (0x0053, false)]
        );
        assert_eq!(w.report(&[0x10, 0xFF], t), None);
    }

    #[test]
    fn a_turning_wheel_stays_lit_until_still() {
        let mut w = Watch::new(Layout::from_descriptor(BT_MOUSE).unwrap());
        let t = Instant::now();
        assert_eq!(w.report(&report(0, 1, 0), t).unwrap(), [(WHEEL_TURN, true)]);
        // More turning: no new press.
        assert_eq!(w.report(&report(0, 1, 0), t + TURN_HOLD / 2).unwrap(), []);
        assert_eq!(w.settle(t + TURN_HOLD), []);
        assert_eq!(w.settle(t + TURN_HOLD * 2), [(WHEEL_TURN, false)]);
        assert_eq!(w.settle(t + TURN_HOLD * 3), []);
        // The thumb wheel too, and both let go when the mouse leaves.
        w.report(&report(0b10, 0, -2), t).unwrap();
        assert_eq!(
            w.release_all(),
            [(0x0051, false), (THUMB_WHEEL_TURN, false)]
        );
    }

    #[test]
    fn a_descriptor_without_report_ids() {
        // A plain three-button mouse: buttons, padding, X, Y, wheel.
        let desc = [
            0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x09, 0x01, 0xA1, 0x00, //
            0x05, 0x09, 0x19, 0x01, 0x29, 0x03, 0x15, 0x00, 0x25, 0x01, //
            0x95, 0x03, 0x75, 0x01, 0x81, 0x02, // 3 buttons
            0x95, 0x01, 0x75, 0x05, 0x81, 0x03, // padding
            0x05, 0x01, 0x09, 0x30, 0x09, 0x31, 0x09, 0x38, //
            0x15, 0x81, 0x25, 0x7F, 0x75, 0x08, 0x95, 0x03, 0x81, 0x06, //
            0xC0, 0xC0,
        ];
        let l = Layout::from_descriptor(&desc).unwrap();
        assert_eq!(l.report_id, None);
        assert_eq!(
            l.wheel,
            Some(Field {
                offset: 24,
                size: 8
            })
        );
        assert_eq!(l.pan, None);
        let s = l.read(&[0b100, 0, 0, 0xFF]).unwrap();
        assert_eq!(s.buttons, 0b100);
        assert!(s.wheel);
    }

    #[test]
    fn no_buttons_no_layout() {
        // The HID++ part alone, as on a receiver's HID++ interface.
        let at = BT_MOUSE
            .windows(3)
            .position(|w| w == [0x06, 0x43, 0xFF])
            .unwrap();
        let desc = &BT_MOUSE[at..];
        assert_eq!(Layout::from_descriptor(desc), None);
        assert_eq!(Layout::from_descriptor(&[]), None);
    }
}
