//! Names and Linux key codes for the keys a shortcut can use.
//!
//! The codes are the kernel's `KEY_*` and `BTN_*` values from
//! `linux/input-event-codes.h`. They are part of the kernel's stable user
//! space interface, so they are written out here rather than pulled from a
//! C header at build time.

use std::fmt;

/// One key, by its Linux key code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key(pub u16);

struct Entry {
    /// The name we print first, then other names we accept, case-insensitively.
    names: &'static [&'static str],
    code: u16,
    modifier: bool,
}

const fn k(names: &'static [&'static str], code: u16) -> Entry {
    Entry {
        names,
        code,
        modifier: false,
    }
}

const fn m(names: &'static [&'static str], code: u16) -> Entry {
    Entry {
        names,
        code,
        modifier: true,
    }
}

#[rustfmt::skip]
const TABLE: &[Entry] = &[
    // Modifiers, in the order they are printed in a shortcut.
    m(&["Ctrl", "Control", "LCtrl"], 29),
    m(&["Alt", "LAlt", "Option"], 56),
    m(&["Shift", "LShift"], 42),
    m(&["Super", "Meta", "Win", "Windows", "Cmd", "Command", "Logo"], 125),
    m(&["RCtrl", "RightCtrl"], 97),
    m(&["AltGr", "RAlt", "RightAlt"], 100),
    m(&["RShift", "RightShift"], 54),
    m(&["RSuper", "RightSuper", "RMeta"], 126),
    // Letters.
    k(&["A"], 30), k(&["B"], 48), k(&["C"], 46), k(&["D"], 32), k(&["E"], 18),
    k(&["F"], 33), k(&["G"], 34), k(&["H"], 35), k(&["I"], 23), k(&["J"], 36),
    k(&["K"], 37), k(&["L"], 38), k(&["M"], 50), k(&["N"], 49), k(&["O"], 24),
    k(&["P"], 25), k(&["Q"], 16), k(&["R"], 19), k(&["S"], 31), k(&["T"], 20),
    k(&["U"], 22), k(&["V"], 47), k(&["W"], 17), k(&["X"], 45), k(&["Y"], 21),
    k(&["Z"], 44),
    // Number row.
    k(&["1"], 2), k(&["2"], 3), k(&["3"], 4), k(&["4"], 5), k(&["5"], 6),
    k(&["6"], 7), k(&["7"], 8), k(&["8"], 9), k(&["9"], 10), k(&["0"], 11),
    // Function keys.
    k(&["F1"], 59), k(&["F2"], 60), k(&["F3"], 61), k(&["F4"], 62),
    k(&["F5"], 63), k(&["F6"], 64), k(&["F7"], 65), k(&["F8"], 66),
    k(&["F9"], 67), k(&["F10"], 68), k(&["F11"], 87), k(&["F12"], 88),
    k(&["F13"], 183), k(&["F14"], 184), k(&["F15"], 185), k(&["F16"], 186),
    k(&["F17"], 187), k(&["F18"], 188), k(&["F19"], 189), k(&["F20"], 190),
    k(&["F21"], 191), k(&["F22"], 192), k(&["F23"], 193), k(&["F24"], 194),
    // Editing and movement.
    k(&["Esc", "Escape"], 1),
    k(&["Tab"], 15),
    k(&["Enter", "Return"], 28),
    k(&["Space"], 57),
    k(&["Backspace"], 14),
    k(&["Delete", "Del"], 111),
    k(&["Insert", "Ins"], 110),
    k(&["Home"], 102),
    k(&["End"], 107),
    k(&["PageUp", "PgUp"], 104),
    k(&["PageDown", "PgDn"], 109),
    k(&["Up"], 103),
    k(&["Down"], 108),
    k(&["Left"], 105),
    k(&["Right"], 106),
    k(&["CapsLock"], 58),
    k(&["Menu", "Compose"], 127),
    k(&["Print", "PrintScreen", "PrtSc", "SysRq"], 99),
    k(&["Pause"], 119),
    k(&["ScrollLock"], 70),
    k(&["NumLock"], 69),
    // Punctuation, by the US key it sits on.
    k(&["Minus", "-"], 12),
    k(&["Equal", "="], 13),
    k(&["BracketLeft", "["], 26),
    k(&["BracketRight", "]"], 27),
    k(&["Semicolon", ";"], 39),
    k(&["Apostrophe", "'"], 40),
    k(&["Grave", "`"], 41),
    k(&["Backslash", "\\"], 43),
    k(&["Comma", ","], 51),
    k(&["Period", "Dot", "."], 52),
    k(&["Slash", "/"], 53),
    // Media and system keys.
    k(&["PlayPause"], 164),
    k(&["NextTrack", "NextSong"], 163),
    k(&["PreviousTrack", "PrevTrack", "PreviousSong"], 165),
    k(&["StopMedia", "StopCD"], 166),
    k(&["VolumeUp"], 115),
    k(&["VolumeDown"], 114),
    k(&["Mute"], 113),
    k(&["MicMute"], 248),
    k(&["BrightnessUp"], 225),
    k(&["BrightnessDown"], 224),
    k(&["Calculator", "Calc"], 140),
    k(&["Mail"], 155),
    k(&["Browser", "WWW", "HomePage"], 172),
    k(&["BrowserBack"], 158),
    k(&["BrowserForward"], 159),
    k(&["BrowserRefresh", "Refresh"], 173),
    k(&["Search"], 217),
    k(&["ZoomIn"], 418),
    k(&["ZoomOut"], 419),
];

impl Key {
    /// Looks a key up by name, ignoring case. `Ctrl`, `ctrl` and `CONTROL`
    /// are the same key.
    pub fn from_name(name: &str) -> Option<Key> {
        TABLE
            .iter()
            .find(|e| e.names.iter().any(|n| n.eq_ignore_ascii_case(name)))
            .map(|e| Key(e.code))
    }

    /// The name this key is printed with, if it is in the table.
    pub fn name(self) -> Option<&'static str> {
        entry(self.0).map(|e| e.names[0])
    }

    /// Whether this is Ctrl, Alt, Shift, Super, or their right-hand twins.
    pub fn is_modifier(self) -> bool {
        entry(self.0).is_some_and(|e| e.modifier)
    }

    /// Where a modifier sorts when a shortcut is printed: Ctrl, Alt, Shift,
    /// Super, then the right-hand ones. Other keys sort last.
    pub(crate) fn modifier_rank(self) -> usize {
        TABLE
            .iter()
            .position(|e| e.modifier && e.code == self.0)
            .unwrap_or(usize::MAX)
    }

    /// Every key code in the table, so the virtual keyboard can declare them.
    pub fn all() -> impl Iterator<Item = Key> {
        TABLE.iter().map(|e| Key(e.code))
    }
}

fn entry(code: u16) -> Option<&'static Entry> {
    TABLE.iter().find(|e| e.code == code)
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.name() {
            Some(n) => f.write_str(n),
            None => write!(f, "Key{}", self.0),
        }
    }
}

/// Mouse button codes (`BTN_*`).
pub(crate) mod btn {
    pub const LEFT: u16 = 0x110;
    pub const RIGHT: u16 = 0x111;
    pub const MIDDLE: u16 = 0x112;
    /// Browsers and file managers treat this as Back.
    pub const SIDE: u16 = 0x113;
    /// Browsers and file managers treat this as Forward.
    pub const EXTRA: u16 = 0x114;
}

/// Relative axis codes (`REL_*`).
pub(crate) mod rel {
    pub const HWHEEL: u16 = 0x06;
    pub const WHEEL: u16 = 0x08;
    pub const WHEEL_HI_RES: u16 = 0x0b;
    pub const HWHEEL_HI_RES: u16 = 0x0c;
    /// One wheel notch in the high-resolution axes.
    pub const HI_RES_PER_NOTCH: i32 = 120;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_and_codes_are_unique() {
        let mut codes = HashSet::new();
        let mut names = HashSet::new();
        for e in TABLE {
            assert!(codes.insert(e.code), "code {} twice", e.code);
            for n in e.names {
                assert!(names.insert(n.to_ascii_lowercase()), "name {n} twice");
            }
        }
    }

    #[test]
    fn lookups_ignore_case_and_accept_aliases() {
        assert_eq!(Key::from_name("ctrl"), Some(Key(29)));
        assert_eq!(Key::from_name("CONTROL"), Some(Key(29)));
        assert_eq!(Key::from_name("win"), Some(Key(125)));
        assert_eq!(Key::from_name("t"), Some(Key(20)));
        assert_eq!(Key::from_name("pgdn"), Some(Key(109)));
        assert_eq!(Key::from_name("nope"), None);
    }

    #[test]
    fn well_known_codes() {
        // Spot checks against linux/input-event-codes.h.
        assert_eq!(Key::from_name("Esc"), Some(Key(1)));
        assert_eq!(Key::from_name("Q"), Some(Key(16)));
        assert_eq!(Key::from_name("Z"), Some(Key(44)));
        assert_eq!(Key::from_name("F12"), Some(Key(88)));
        assert_eq!(Key::from_name("Super"), Some(Key(125)));
        assert_eq!(Key::from_name("PlayPause"), Some(Key(164)));
        assert_eq!(Key::from_name("ZoomIn"), Some(Key(0x1a2)));
    }

    #[test]
    fn modifiers_sort_ctrl_alt_shift_super() {
        let order: Vec<_> = ["Super", "Shift", "Alt", "Ctrl"]
            .iter()
            .map(|n| Key::from_name(n).unwrap())
            .collect();
        let mut sorted = order.clone();
        sorted.sort_by_key(|k| k.modifier_rank());
        let names: Vec<_> = sorted.iter().map(|k| k.to_string()).collect();
        assert_eq!(names, ["Ctrl", "Alt", "Shift", "Super"]);
        assert!(!Key::from_name("T").unwrap().is_modifier());
    }
}
