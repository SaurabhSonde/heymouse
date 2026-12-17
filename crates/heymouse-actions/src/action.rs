//! The things a button can do.

use std::fmt;
use std::str::FromStr;

use crate::keys::{btn, Key};
use crate::shortcut::{ParseShortcutError, Shortcut};

/// One thing a button does when pressed.
///
/// Every action can be written as short text, which `heymouse-cli` takes on
/// its command line and which reads back the same way it is printed:
///
/// | Text | Meaning |
/// |---|---|
/// | `key:Ctrl+Shift+T` | press a keyboard shortcut, held while the button is held |
/// | `click:back` | press a mouse button: `left`, `right`, `middle`, `back`, `forward` |
/// | `scroll:down` or `scroll:down:3` | scroll one or more notches: `up`, `down`, `left`, `right` |
/// | `media:play-pause` | a media or system key (see [`MediaKey`]) |
/// | `run:gnome-screenshot -i` | run a command with `sh -c`, as the logged-in user |
/// | `profile:Editing` | switch to another settings profile |
/// | `ring` | open the action ring |
/// | `overview:show`, `overview:hide` | open or close GNOME's window overview |
/// | `none` | do nothing; the button is silenced |
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Shortcut(Shortcut),
    Click(MouseButton),
    Scroll {
        direction: ScrollDirection,
        notches: u8,
    },
    Media(MediaKey),
    Run(String),
    SwitchProfile(String),
    OpenRing,
    /// Open (`true`) or close (`false`) GNOME's window overview. Opening
    /// it when it's open, or closing it when it's closed, does nothing.
    Overview(bool),
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

impl MouseButton {
    const ALL: [(MouseButton, &'static str); 5] = [
        (MouseButton::Left, "left"),
        (MouseButton::Right, "right"),
        (MouseButton::Middle, "middle"),
        (MouseButton::Back, "back"),
        (MouseButton::Forward, "forward"),
    ];

    /// The `BTN_*` code a real mouse would send for this button.
    pub fn code(self) -> u16 {
        match self {
            MouseButton::Left => btn::LEFT,
            MouseButton::Right => btn::RIGHT,
            MouseButton::Middle => btn::MIDDLE,
            MouseButton::Back => btn::SIDE,
            MouseButton::Forward => btn::EXTRA,
        }
    }

    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(b, _)| *b == self)
            .expect("all listed")
            .1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollDirection {
    Up,
    Down,
    Left,
    Right,
}

impl ScrollDirection {
    const ALL: [(ScrollDirection, &'static str); 4] = [
        (ScrollDirection::Up, "up"),
        (ScrollDirection::Down, "down"),
        (ScrollDirection::Left, "left"),
        (ScrollDirection::Right, "right"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(d, _)| *d == self)
            .expect("all listed")
            .1
    }
}

/// Media and system keys, as offered in the settings app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaKey {
    PlayPause,
    Next,
    Previous,
    Stop,
    VolumeUp,
    VolumeDown,
    Mute,
    MicMute,
    BrightnessUp,
    BrightnessDown,
}

impl MediaKey {
    const ALL: [(MediaKey, &'static str, &'static str); 10] = [
        (MediaKey::PlayPause, "play-pause", "PlayPause"),
        (MediaKey::Next, "next", "NextTrack"),
        (MediaKey::Previous, "previous", "PreviousTrack"),
        (MediaKey::Stop, "stop", "StopMedia"),
        (MediaKey::VolumeUp, "volume-up", "VolumeUp"),
        (MediaKey::VolumeDown, "volume-down", "VolumeDown"),
        (MediaKey::Mute, "mute", "Mute"),
        (MediaKey::MicMute, "mic-mute", "MicMute"),
        (MediaKey::BrightnessUp, "brightness-up", "BrightnessUp"),
        (
            MediaKey::BrightnessDown,
            "brightness-down",
            "BrightnessDown",
        ),
    ];

    fn entry(self) -> &'static (MediaKey, &'static str, &'static str) {
        Self::ALL.iter().find(|e| e.0 == self).expect("all listed")
    }

    pub fn name(self) -> &'static str {
        self.entry().1
    }

    pub fn key(self) -> Key {
        Key::from_name(self.entry().2).expect("media key names are in the key table")
    }

    pub fn all() -> impl Iterator<Item = MediaKey> {
        Self::ALL.iter().map(|e| e.0)
    }
}

/// Why an action's text could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseActionError {
    UnknownKind(String),
    Shortcut(ParseShortcutError),
    UnknownChoice {
        kind: &'static str,
        value: String,
        choices: Vec<&'static str>,
    },
    BadNotches(String),
    MissingValue(&'static str),
}

impl fmt::Display for ParseActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownKind(k) => write!(
                f,
                "\"{k}\" isn't an action; use key:, click:, scroll:, media:, run:, profile:, ring or none"
            ),
            Self::Shortcut(e) => e.fmt(f),
            Self::UnknownChoice {
                kind,
                value,
                choices,
            } => write!(
                f,
                "\"{value}\" isn't a {kind}; use one of {}",
                choices.join(", ")
            ),
            Self::BadNotches(n) => write!(f, "\"{n}\" isn't a number of notches from 1 to 20"),
            Self::MissingValue(kind) => write!(f, "{kind}: needs a value after the colon"),
        }
    }
}

impl std::error::Error for ParseActionError {}

/// The most notches one scroll action may send, so a typo can't fling a page.
const MAX_NOTCHES: u8 = 20;

fn pick<T: Copy>(
    kind: &'static str,
    value: &str,
    table: impl Iterator<Item = (T, &'static str)> + Clone,
) -> Result<T, ParseActionError> {
    table
        .clone()
        .find(|(_, n)| n.eq_ignore_ascii_case(value.trim()))
        .map(|(t, _)| t)
        .ok_or_else(|| ParseActionError::UnknownChoice {
            kind,
            value: value.trim().to_string(),
            choices: table.map(|(_, n)| n).collect(),
        })
}

impl FromStr for Action {
    type Err = ParseActionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        let (kind, value) = match s.split_once(':') {
            Some((k, v)) => (k.trim(), Some(v)),
            None => (s, None),
        };
        let need = |name: &'static str| -> Result<&str, ParseActionError> {
            match value {
                Some(v) if !v.trim().is_empty() => Ok(v),
                _ => Err(ParseActionError::MissingValue(name)),
            }
        };
        match kind.to_ascii_lowercase().as_str() {
            "key" => Ok(Action::Shortcut(
                need("key")?.parse().map_err(ParseActionError::Shortcut)?,
            )),
            "click" => Ok(Action::Click(pick(
                "mouse button",
                need("click")?,
                MouseButton::ALL.iter().copied(),
            )?)),
            "scroll" => {
                let v = need("scroll")?;
                let (dir, count) = match v.split_once(':') {
                    Some((d, c)) => (d, Some(c.trim())),
                    None => (v, None),
                };
                let direction = pick(
                    "scroll direction",
                    dir,
                    ScrollDirection::ALL.iter().copied(),
                )?;
                let notches = match count {
                    None => 1,
                    Some(c) => match c.parse::<u8>() {
                        Ok(n) if (1..=MAX_NOTCHES).contains(&n) => n,
                        _ => return Err(ParseActionError::BadNotches(c.to_string())),
                    },
                };
                Ok(Action::Scroll { direction, notches })
            }
            "media" => Ok(Action::Media(pick(
                "media key",
                need("media")?,
                MediaKey::ALL.iter().map(|e| (e.0, e.1)),
            )?)),
            // The command is kept exactly as written, spaces and all.
            "run" => Ok(Action::Run(need("run")?.trim().to_string())),
            "profile" => Ok(Action::SwitchProfile(need("profile")?.trim().to_string())),
            "ring" if value.is_none() => Ok(Action::OpenRing),
            "overview" => match need("overview")?.trim().to_ascii_lowercase().as_str() {
                "show" => Ok(Action::Overview(true)),
                "hide" => Ok(Action::Overview(false)),
                _ => Err(ParseActionError::UnknownKind(s.to_string())),
            },
            "none" if value.is_none() => Ok(Action::Nothing),
            _ => Err(ParseActionError::UnknownKind(s.to_string())),
        }
    }
}

/// Shortcuts with a well-known job on GNOME and in most apps, named the
/// way the settings app names them.
const KNOWN_SHORTCUTS: [(&str, &str); 19] = [
    ("Super", "Show all windows"),
    ("Super+A", "Show apps"),
    ("Super+D", "Show desktop"),
    ("Super+PageUp", "Desktop to the left"),
    ("Super+PageDown", "Desktop to the right"),
    ("Super+L", "Lock screen"),
    ("Alt+Left", "Back"),
    ("Alt+Right", "Forward"),
    ("Ctrl+Tab", "Switch tabs"),
    ("Ctrl+C", "Copy"),
    ("Ctrl+V", "Paste"),
    ("Ctrl+X", "Cut"),
    ("Ctrl+Z", "Undo"),
    ("Ctrl+Shift+Z", "Redo"),
    ("Print", "Screenshot"),
    ("Ctrl+PageUp", "Previous tab"),
    ("Ctrl+PageDown", "Next tab"),
    ("Ctrl+Shift+T", "Reopen closed tab"),
    ("Ctrl+F", "Find"),
];

impl Action {
    /// A short name for people, as the settings app and the action ring
    /// show it: "Copy" for `key:Ctrl+C`, "Play or pause" for
    /// `media:play-pause`. A shortcut without a well-known job is shown as
    /// its keys.
    pub fn label(&self) -> String {
        match self {
            Action::Shortcut(s) => KNOWN_SHORTCUTS
                .iter()
                .find(|(text, _)| text.parse::<Shortcut>().is_ok_and(|k| k == *s))
                .map_or_else(|| s.to_string(), |(_, name)| (*name).to_string()),
            Action::Click(b) => match b {
                MouseButton::Left => "Left click",
                MouseButton::Right => "Right click",
                MouseButton::Middle => "Middle click",
                MouseButton::Back => "Back",
                MouseButton::Forward => "Forward",
            }
            .to_string(),
            Action::Scroll { direction, .. } => format!("Scroll {}", direction.name()),
            Action::Media(m) => match m {
                MediaKey::PlayPause => "Play or pause",
                MediaKey::Next => "Next song",
                MediaKey::Previous => "Previous song",
                MediaKey::Stop => "Stop",
                MediaKey::VolumeUp => "Volume up",
                MediaKey::VolumeDown => "Volume down",
                MediaKey::Mute => "Mute",
                MediaKey::MicMute => "Mute microphone",
                MediaKey::BrightnessUp => "Brighter",
                MediaKey::BrightnessDown => "Dimmer",
            }
            .to_string(),
            Action::Run(cmd) => format!("Run {cmd}"),
            Action::SwitchProfile(p) => format!("Profile {p}"),
            Action::OpenRing => "Action ring".to_string(),
            Action::Overview(true) => "Open window overview".to_string(),
            Action::Overview(false) => "Close window overview".to_string(),
            Action::Nothing => String::new(),
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Action::Shortcut(s) => write!(f, "key:{s}"),
            Action::Click(b) => write!(f, "click:{}", b.name()),
            Action::Scroll {
                direction,
                notches: 1,
            } => write!(f, "scroll:{}", direction.name()),
            Action::Scroll { direction, notches } => {
                write!(f, "scroll:{}:{notches}", direction.name())
            }
            Action::Media(m) => write!(f, "media:{}", m.name()),
            Action::Run(c) => write!(f, "run:{c}"),
            Action::SwitchProfile(p) => write!(f, "profile:{p}"),
            Action::OpenRing => f.write_str("ring"),
            Action::Overview(true) => f.write_str("overview:show"),
            Action::Overview(false) => f.write_str("overview:hide"),
            Action::Nothing => f.write_str("none"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Result<Action, ParseActionError> {
        s.parse()
    }

    #[test]
    fn labels_for_people() {
        let l = |s: &str| p(s).unwrap().label();
        assert_eq!(l("key:ctrl+c"), "Copy");
        assert_eq!(l("key:Super"), "Show all windows");
        assert_eq!(l("key:Shift+Ctrl+Z"), "Redo");
        assert_eq!(l("key:Ctrl+Alt+M"), "Ctrl+Alt+M");
        assert_eq!(l("media:play-pause"), "Play or pause");
        assert_eq!(l("media:mic-mute"), "Mute microphone");
        assert_eq!(l("click:back"), "Back");
        assert_eq!(l("none"), "");
        for (text, _) in KNOWN_SHORTCUTS {
            assert!(text.parse::<Shortcut>().is_ok(), "{text}");
        }
    }

    #[test]
    fn parses_every_kind() {
        assert_eq!(
            p("key:Ctrl+Z").unwrap(),
            Action::Shortcut("Ctrl+Z".parse().unwrap())
        );
        assert_eq!(p("click:Back").unwrap(), Action::Click(MouseButton::Back));
        assert_eq!(
            p("scroll:down").unwrap(),
            Action::Scroll {
                direction: ScrollDirection::Down,
                notches: 1
            }
        );
        assert_eq!(
            p("scroll:left:3").unwrap(),
            Action::Scroll {
                direction: ScrollDirection::Left,
                notches: 3
            }
        );
        assert_eq!(
            p("media:play-pause").unwrap(),
            Action::Media(MediaKey::PlayPause)
        );
        assert_eq!(
            p("run: gnome-screenshot -i ").unwrap(),
            Action::Run("gnome-screenshot -i".into())
        );
        assert_eq!(p("run:a:b").unwrap(), Action::Run("a:b".into()));
        assert_eq!(
            p("profile:Editing").unwrap(),
            Action::SwitchProfile("Editing".into())
        );
        assert_eq!(p("ring").unwrap(), Action::OpenRing);
        assert_eq!(p("overview:show").unwrap(), Action::Overview(true));
        assert_eq!(p("overview:Hide").unwrap(), Action::Overview(false));
        assert!(p("overview:spin").is_err());
        assert!(p("overview").is_err());
        assert_eq!(p("NONE").unwrap(), Action::Nothing);
    }

    #[test]
    fn rejects_bad_actions() {
        assert!(matches!(p("jump"), Err(ParseActionError::UnknownKind(_))));
        assert!(matches!(
            p("ring:now"),
            Err(ParseActionError::UnknownKind(_))
        ));
        assert_eq!(p("key:"), Err(ParseActionError::MissingValue("key")));
        assert_eq!(p("run:  "), Err(ParseActionError::MissingValue("run")));
        assert!(matches!(
            p("key:Ctrl+Nope"),
            Err(ParseActionError::Shortcut(_))
        ));
        assert!(matches!(
            p("click:side"),
            Err(ParseActionError::UnknownChoice { .. })
        ));
        assert!(matches!(
            p("media:louder"),
            Err(ParseActionError::UnknownChoice { .. })
        ));
        assert!(matches!(
            p("scroll:up:0"),
            Err(ParseActionError::BadNotches(_))
        ));
        assert!(matches!(
            p("scroll:up:21"),
            Err(ParseActionError::BadNotches(_))
        ));
        assert!(matches!(
            p("scroll:up:x"),
            Err(ParseActionError::BadNotches(_))
        ));
    }

    #[test]
    fn display_round_trips() {
        for s in [
            "key:Ctrl+Shift+T",
            "click:forward",
            "scroll:up",
            "scroll:right:4",
            "media:volume-down",
            "run:notify-send hi",
            "profile:Gaming",
            "ring",
            "none",
        ] {
            let a = p(s).unwrap();
            assert_eq!(a.to_string(), s);
            assert_eq!(p(&a.to_string()).unwrap(), a);
        }
    }

    #[test]
    fn media_keys_map_to_real_keys() {
        for m in MediaKey::all() {
            assert!(m.key().0 > 0, "{m:?}");
        }
        assert_eq!(MediaKey::PlayPause.key().0, 164);
        assert_eq!(MouseButton::Back.code(), 0x113);
        assert_eq!(MouseButton::Forward.code(), 0x114);
    }
}
