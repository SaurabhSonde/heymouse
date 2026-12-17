//! The slots a profile can set, and looking up what a slot does in the
//! active profile.
//!
//! A profile only stores what it changes. To find what a slot does, look
//! in the profile, then its parent, and so on up to All apps.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::binding::Binding;
use crate::schema::{Config, Profile, ProfileKind, ALL_APPS};

/// The buttons a user can change. Left click can't be changed, so it isn't
/// here: that way no settings file can take away the left button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ButtonSlot {
    Right,
    Middle,
    ModeShift,
    ThumbWheel,
    Forward,
    Back,
    HapticPanel,
    Gesture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GestureSlot {
    Press,
    Up,
    Down,
    Left,
    Right,
}

/// The action ring's eight slots, clockwise from the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RingSlot {
    Up,
    UpRight,
    Right,
    DownRight,
    Down,
    DownLeft,
    Left,
    UpLeft,
}

impl RingSlot {
    pub const ALL: [RingSlot; 8] = [
        RingSlot::Up,
        RingSlot::UpRight,
        RingSlot::Right,
        RingSlot::DownRight,
        RingSlot::Down,
        RingSlot::DownLeft,
        RingSlot::Left,
        RingSlot::UpLeft,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    /// A profile's parent isn't in the file.
    UnknownParent { profile: String, parent: String },
    /// Following parents comes back to where it started.
    Loop(String),
    /// Only the profile with id `all` can be of kind `all`, and it can't
    /// have a parent.
    MisplacedAll(String),
    /// An app or site profile with nothing to match.
    EmptyMatch(String),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProfileError::UnknownParent { profile, parent } => {
                write!(
                    f,
                    "profile {profile:?} falls back to {parent:?}, which doesn't exist"
                )
            }
            ProfileError::Loop(p) => write!(f, "profile {p:?} falls back to itself"),
            ProfileError::MisplacedAll(p) => {
                write!(f, "profile {p:?}: only `all` is the All apps profile")
            }
            ProfileError::EmptyMatch(p) => write!(f, "profile {p:?} has nothing to match"),
        }
    }
}

impl std::error::Error for ProfileError {}

impl Config {
    /// The chain of profiles to look in, from `id` up to All apps. An
    /// unknown id gives just All apps.
    pub fn profile_chain(&self, id: &str) -> Vec<&Profile> {
        let mut chain = Vec::new();
        let mut seen = Vec::new();
        let mut current = Some(id);
        while let Some(pid) = current {
            if seen.contains(&pid) {
                break;
            }
            seen.push(pid);
            let Some(p) = self.profiles.get(pid) else {
                break;
            };
            chain.push(p);
            current = if pid == ALL_APPS {
                None
            } else {
                Some(p.parent.as_deref().unwrap_or(ALL_APPS))
            };
        }
        if seen.last() != Some(&ALL_APPS) {
            if let Some(all) = self.profiles.get(ALL_APPS) {
                chain.push(all);
            }
        }
        chain
    }

    /// What a button does in profile `id`.
    pub fn button(&self, id: &str, slot: ButtonSlot) -> Option<&Binding> {
        self.profile_chain(id)
            .into_iter()
            .find_map(|p| p.buttons.get(&slot))
    }

    pub fn gesture(&self, id: &str, slot: GestureSlot) -> Option<&Binding> {
        self.profile_chain(id)
            .into_iter()
            .find_map(|p| p.gestures.get(&slot))
    }

    pub fn ring(&self, id: &str, slot: RingSlot) -> Option<&Binding> {
        self.profile_chain(id)
            .into_iter()
            .find_map(|p| p.ring.get(&slot))
    }

    /// Checks the profiles fit together. All apps is put back with its
    /// defaults first if the file left it out.
    pub fn check_profiles(&mut self) -> Result<(), ProfileError> {
        self.profiles
            .entry(ALL_APPS.to_string())
            .or_insert_with(Profile::all_apps);
        for (id, p) in &self.profiles {
            let is_all = id == ALL_APPS;
            if is_all != (p.kind == ProfileKind::All) || (is_all && p.parent.is_some()) {
                return Err(ProfileError::MisplacedAll(id.clone()));
            }
            if !is_all && p.matches.trim().is_empty() {
                return Err(ProfileError::EmptyMatch(id.clone()));
            }
            if let Some(parent) = &p.parent {
                if !self.profiles.contains_key(parent) {
                    return Err(ProfileError::UnknownParent {
                        profile: id.clone(),
                        parent: parent.clone(),
                    });
                }
            }
            // Walk up; reaching All apps within the number of profiles
            // means there is no loop.
            let mut current = id.as_str();
            let mut steps = 0;
            while current != ALL_APPS {
                steps += 1;
                if steps > self.profiles.len() {
                    return Err(ProfileError::Loop(id.clone()));
                }
                current = self.profiles[current].parent.as_deref().unwrap_or(ALL_APPS);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn app(parent: Option<&str>, matches: &str) -> Profile {
        Profile {
            name: matches.into(),
            kind: ProfileKind::App,
            matches: matches.into(),
            parent: parent.map(Into::into),
            buttons: BTreeMap::new(),
            gestures: BTreeMap::new(),
            ring: BTreeMap::new(),
        }
    }

    #[test]
    fn lookup_falls_back_through_parents() {
        let mut c = Config::default();
        let mut chrome = app(None, "google-chrome");
        chrome
            .buttons
            .insert(ButtonSlot::ThumbWheel, "key:Ctrl+Tab".parse().unwrap());
        let mut figma = app(Some("chrome"), "figma.com");
        figma.kind = ProfileKind::Site;
        figma.ring.insert(RingSlot::Up, "key:F".parse().unwrap());
        c.profiles.insert("chrome".into(), chrome);
        c.profiles.insert("figma".into(), figma);
        c.check_profiles().unwrap();

        assert_eq!(
            c.button("figma", ButtonSlot::ThumbWheel)
                .unwrap()
                .to_string(),
            "key:Ctrl+Tab"
        );
        assert_eq!(c.ring("figma", RingSlot::Up).unwrap().to_string(), "key:F");
        assert_eq!(
            c.ring("figma", RingSlot::UpRight).unwrap().to_string(),
            "key:Print"
        );
        assert_eq!(
            c.button("all", ButtonSlot::ThumbWheel).unwrap().to_string(),
            "hscroll"
        );
        // Unknown profile: All apps.
        assert_eq!(
            c.gesture("nope", GestureSlot::Up).unwrap().to_string(),
            "overview:show"
        );
    }

    #[test]
    fn bad_profiles_are_found() {
        let mut c = Config::default();
        c.profiles.insert("a".into(), app(Some("b"), "a"));
        c.profiles.insert("b".into(), app(Some("a"), "b"));
        assert!(matches!(c.check_profiles(), Err(ProfileError::Loop(_))));
        // The lookup still ends, at All apps.
        assert!(c.button("a", ButtonSlot::Right).is_some());

        let mut c = Config::default();
        c.profiles.insert("x".into(), app(Some("missing"), "x"));
        assert!(matches!(
            c.check_profiles(),
            Err(ProfileError::UnknownParent { .. })
        ));

        let mut c = Config::default();
        c.profiles.insert("x".into(), app(None, " "));
        assert!(matches!(
            c.check_profiles(),
            Err(ProfileError::EmptyMatch(_))
        ));

        let mut c = Config::default();
        let mut fake = app(None, "x");
        fake.kind = ProfileKind::All;
        c.profiles.insert("x".into(), fake);
        assert!(matches!(
            c.check_profiles(),
            Err(ProfileError::MisplacedAll(_))
        ));
    }

    #[test]
    fn all_apps_comes_back_if_removed() {
        let mut c = Config::default();
        c.profiles.clear();
        c.check_profiles().unwrap();
        assert_eq!(c.profiles[ALL_APPS], Profile::all_apps());
    }
}
