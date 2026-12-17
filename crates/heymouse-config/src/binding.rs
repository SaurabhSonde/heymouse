//! What a button, gesture or ring slot does, as written in the file.
//!
//! Most bindings are an [`Action`] in its text form (`key:Ctrl+C`,
//! `media:play-pause`, `ring`, ...). A few are handled by the service
//! itself rather than sent as input, because they need the mouse:
//!
//! | Text | Meaning |
//! | --- | --- |
//! | `gestures` | hold and move for the five gestures |
//! | `hscroll` | the thumb wheel scrolls sideways (its normal job) |
//! | `zoom` | the thumb wheel zooms (Ctrl + scroll) |
//! | `scroll-mode` | switch the main wheel between ratchet and free spin |
//! | `dpi-cycle` | step through pointer speeds |

use std::fmt;
use std::str::FromStr;

use heymouse_actions::{Action, ParseActionError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Binding {
    Action(Action),
    Gestures,
    HorizontalScroll,
    Zoom,
    ScrollMode,
    DpiCycle,
}

const BUILT_IN: [(&str, Binding); 5] = [
    ("gestures", Binding::Gestures),
    ("hscroll", Binding::HorizontalScroll),
    ("zoom", Binding::Zoom),
    ("scroll-mode", Binding::ScrollMode),
    ("dpi-cycle", Binding::DpiCycle),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseBindingError(pub ParseActionError);

impl fmt::Display for ParseBindingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for ParseBindingError {}

impl FromStr for Binding {
    type Err = ParseBindingError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let t = s.trim();
        if let Some((_, b)) = BUILT_IN.iter().find(|(n, _)| n.eq_ignore_ascii_case(t)) {
            return Ok(b.clone());
        }
        t.parse().map(Binding::Action).map_err(ParseBindingError)
    }
}

impl Binding {
    /// A short name for people, as the settings app and the action ring
    /// show it. See [`Action::label`].
    pub fn label(&self) -> String {
        match self {
            Binding::Action(a) => a.label(),
            Binding::Gestures => "Gestures".into(),
            Binding::HorizontalScroll => "Horizontal scroll".into(),
            Binding::Zoom => "Zoom".into(),
            Binding::ScrollMode => "Change scroll mode".into(),
            Binding::DpiCycle => "Cycle pointer speed".into(),
        }
    }
}

impl fmt::Display for Binding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Binding::Action(a) => a.fmt(f),
            other => {
                let name = BUILT_IN
                    .iter()
                    .find(|(_, b)| b == other)
                    .map_or("", |(n, _)| *n);
                f.write_str(name)
            }
        }
    }
}

impl TryFrom<String> for Binding {
    type Error = ParseBindingError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl From<Binding> for String {
    fn from(b: Binding) -> String {
        b.to_string()
    }
}

/// Shorthand for the defaults: parses a binding that is known to be valid.
pub(crate) fn b(s: &str) -> Binding {
    s.parse()
        .unwrap_or_else(|e| panic!("default binding {s:?} doesn't parse: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_ins_and_actions_round_trip() {
        for s in [
            "gestures",
            "hscroll",
            "zoom",
            "scroll-mode",
            "dpi-cycle",
            "ring",
            "key:Ctrl+C",
            "media:play-pause",
            "click:back",
            "none",
        ] {
            let parsed: Binding = s.parse().unwrap();
            assert_eq!(
                parsed.to_string().parse::<Binding>().unwrap(),
                parsed,
                "{s}"
            );
        }
        assert_eq!("Gestures".parse::<Binding>().unwrap(), Binding::Gestures);
        assert!("key:Nope".parse::<Binding>().is_err());
    }
}
