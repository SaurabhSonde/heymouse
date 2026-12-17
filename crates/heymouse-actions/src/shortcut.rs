//! Keyboard shortcuts written as text, like `Ctrl+Shift+T`.

use std::fmt;
use std::str::FromStr;

use crate::keys::Key;

/// A set of modifiers and at most one other key, pressed together.
///
/// A shortcut may be only modifiers (`Super` alone opens the GNOME overview)
/// or only one key (`F5`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    modifiers: Vec<Key>,
    key: Option<Key>,
}

/// Why a shortcut's text could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseShortcutError {
    Empty,
    /// A part between `+` signs that isn't a key we know.
    UnknownKey(String),
    /// Two keys that aren't modifiers, like `Ctrl+A+B`.
    TwoKeys(String, String),
    /// The same key twice, like `Ctrl+Ctrl+T`.
    Repeated(String),
}

impl fmt::Display for ParseShortcutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the shortcut is empty"),
            Self::UnknownKey(k) => write!(f, "\"{k}\" isn't a key HeyMouse knows"),
            Self::TwoKeys(a, b) => write!(
                f,
                "a shortcut can have only one key besides Ctrl, Alt, Shift and Super, but it has {a} and {b}"
            ),
            Self::Repeated(k) => write!(f, "{k} appears twice"),
        }
    }
}

impl std::error::Error for ParseShortcutError {}

impl Shortcut {
    /// Builds a shortcut from keys already looked up.
    pub fn new(modifiers: Vec<Key>, key: Option<Key>) -> Result<Self, ParseShortcutError> {
        let mut parts: Vec<Key> = modifiers;
        if let Some(k) = key {
            parts.push(k);
        }
        Self::from_keys(parts)
    }

    fn from_keys(keys: Vec<Key>) -> Result<Self, ParseShortcutError> {
        if keys.is_empty() {
            return Err(ParseShortcutError::Empty);
        }
        let mut modifiers: Vec<Key> = Vec::new();
        let mut key: Option<Key> = None;
        for k in keys {
            if modifiers.contains(&k) || key == Some(k) {
                return Err(ParseShortcutError::Repeated(k.to_string()));
            }
            if k.is_modifier() {
                modifiers.push(k);
            } else if let Some(existing) = key {
                return Err(ParseShortcutError::TwoKeys(
                    existing.to_string(),
                    k.to_string(),
                ));
            } else {
                key = Some(k);
            }
        }
        modifiers.sort_by_key(|k| k.modifier_rank());
        Ok(Shortcut { modifiers, key })
    }

    pub fn modifiers(&self) -> &[Key] {
        &self.modifiers
    }

    pub fn key(&self) -> Option<Key> {
        self.key
    }

    /// The keys in the order they are pressed: modifiers first, then the key.
    /// Release them in the reverse order.
    pub fn press_order(&self) -> impl Iterator<Item = Key> + '_ {
        self.modifiers.iter().copied().chain(self.key)
    }
}

impl FromStr for Shortcut {
    type Err = ParseShortcutError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        if s.is_empty() {
            return Err(ParseShortcutError::Empty);
        }
        // `+` separates keys, so the plus key itself is written "Plus" and
        // means Shift+Equal on a US layout. A trailing "++" ("Ctrl++") is
        // read the same way.
        let mut parts: Vec<&str> = s.split('+').collect();
        let n = parts.len();
        if s == "+" {
            parts = vec!["Plus"];
        } else if n >= 3 && parts[n - 1].trim().is_empty() && parts[n - 2].trim().is_empty() {
            parts.truncate(n - 2);
            parts.push("Plus");
        }
        let mut keys = Vec::new();
        for part in parts {
            let part = part.trim();
            if part.is_empty() {
                return Err(ParseShortcutError::UnknownKey(s.to_string()));
            }
            if part.eq_ignore_ascii_case("plus") {
                let shift = Key::from_name("Shift").expect("in table");
                if !keys.contains(&shift) {
                    keys.push(shift);
                }
                keys.push(Key::from_name("Equal").expect("in table"));
            } else {
                keys.push(
                    Key::from_name(part)
                        .ok_or_else(|| ParseShortcutError::UnknownKey(part.to_string()))?,
                );
            }
        }
        Self::from_keys(keys)
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for k in self.press_order() {
            if !first {
                f.write_str("+")?;
            }
            first = false;
            write!(f, "{k}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Result<Shortcut, ParseShortcutError> {
        s.parse()
    }

    #[test]
    fn parses_common_shortcuts() {
        let s = p("Ctrl+Shift+T").unwrap();
        assert_eq!(s.to_string(), "Ctrl+Shift+T");
        let codes: Vec<u16> = s.press_order().map(|k| k.0).collect();
        assert_eq!(codes, [29, 42, 20]);

        assert_eq!(p("Super+Left").unwrap().to_string(), "Super+Left");
        assert_eq!(p("F5").unwrap().to_string(), "F5");
        assert_eq!(p("Super").unwrap().to_string(), "Super");
        assert_eq!(p("Super").unwrap().key(), None);
    }

    #[test]
    fn normalises_case_spacing_aliases_and_order() {
        assert_eq!(p(" shift + ctrl + t ").unwrap().to_string(), "Ctrl+Shift+T");
        assert_eq!(p("win+alt+del").unwrap().to_string(), "Alt+Super+Delete");
        assert_eq!(p("cmd+c").unwrap(), p("Super+C").unwrap());
    }

    #[test]
    fn plus_key() {
        assert_eq!(p("Ctrl+Plus").unwrap().to_string(), "Ctrl+Shift+Equal");
        assert_eq!(p("Ctrl++").unwrap().to_string(), "Ctrl+Shift+Equal");
        assert_eq!(p("Ctrl+=").unwrap().to_string(), "Ctrl+Equal");
    }

    #[test]
    fn rejects_bad_shortcuts() {
        assert_eq!(p(""), Err(ParseShortcutError::Empty));
        assert_eq!(p("   "), Err(ParseShortcutError::Empty));
        assert_eq!(
            p("Ctrl+Banana"),
            Err(ParseShortcutError::UnknownKey("Banana".into()))
        );
        assert_eq!(
            p("Ctrl+A+B"),
            Err(ParseShortcutError::TwoKeys("A".into(), "B".into()))
        );
        assert_eq!(
            p("Ctrl+ctrl+T"),
            Err(ParseShortcutError::Repeated("Ctrl".into()))
        );
        assert!(p("Ctrl+").is_err());
        assert!(p("+T").is_err());
        assert!(p("Ctrl++T").is_err());
    }

    #[test]
    fn display_round_trips() {
        for s in [
            "Ctrl+Alt+Delete",
            "Super+Up",
            "Alt+Tab",
            "PlayPause",
            "Ctrl+Slash",
        ] {
            let parsed = p(s).unwrap();
            assert_eq!(p(&parsed.to_string()).unwrap(), parsed);
        }
    }
}
