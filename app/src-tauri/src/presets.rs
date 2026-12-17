//! Ready-made profiles for apps people use a lot. When you add one of these
//! apps, its profile starts with a few changes from All apps that suit it.
//! Each is only a start: every slot can still be changed or put back.

use crate::edit::Edit;
use heymouse_config::{ButtonSlot, GestureSlot, RingSlot};

pub struct Preset {
    /// For people, as the add list shows it: "Has a browser preset".
    pub name: &'static str,
    /// App ids and window classes this preset is for. Compared lower-cased,
    /// on the whole id or its last dotted part.
    pub apps: &'static [&'static str],
    pub buttons: &'static [(ButtonSlot, &'static str)],
    pub gestures: &'static [(GestureSlot, &'static str)],
    pub ring: &'static [(RingSlot, &'static str)],
}

pub const PRESETS: &[Preset] = &[
    Preset {
        name: "Browser",
        apps: &[
            "firefox",
            "org.mozilla.firefox",
            "google-chrome",
            "chromium",
            "chromium-browser",
            "brave-browser",
            "microsoft-edge",
            "vivaldi-stable",
            "org.gnome.epiphany",
        ],
        buttons: &[],
        // Swipe through tabs, and bring back the tab you just closed.
        gestures: &[
            (GestureSlot::Left, "key:Ctrl+PageUp"),
            (GestureSlot::Right, "key:Ctrl+PageDown"),
        ],
        ring: &[(RingSlot::Left, "key:Ctrl+Shift+T")],
    },
    Preset {
        name: "VS Code",
        apps: &[
            "code",
            "code-oss",
            "com.visualstudio.code",
            "codium",
            "vscodium",
        ],
        // Back and forward move through where you've been in the code.
        buttons: &[
            (ButtonSlot::Back, "key:Ctrl+Alt+Minus"),
            (ButtonSlot::Forward, "key:Ctrl+Shift+Minus"),
        ],
        gestures: &[],
        ring: &[
            (RingSlot::Up, "key:Ctrl+Shift+P"),
            (RingSlot::UpRight, "key:Ctrl+Grave"),
            (RingSlot::Right, "key:Ctrl+Shift+I"),
        ],
    },
    Preset {
        name: "Terminal",
        apps: &[
            "org.gnome.terminal",
            "gnome-terminal-server",
            "org.gnome.ptyxis",
            "org.gnome.console",
            "kgx",
            "konsole",
            "org.kde.konsole",
            "kitty",
            "alacritty",
        ],
        buttons: &[],
        gestures: &[],
        // Copy and paste in a terminal take Shift too; plain Ctrl+C would
        // stop the program running there.
        ring: &[
            (RingSlot::Up, "key:Ctrl+Shift+N"),
            (RingSlot::UpRight, "key:Ctrl+Shift+F"),
            (RingSlot::DownLeft, "key:Ctrl+Shift+C"),
            (RingSlot::UpLeft, "key:Ctrl+Shift+V"),
        ],
    },
    Preset {
        name: "Figma",
        apps: &["figma-linux", "figma", "io.github.figma_linux.figma_linux"],
        buttons: &[],
        // Undo and redo on a swipe, zoom to fit at the top of the ring.
        gestures: &[
            (GestureSlot::Left, "key:Ctrl+Z"),
            (GestureSlot::Right, "key:Ctrl+Shift+Z"),
        ],
        ring: &[(RingSlot::Up, "key:Shift+1")],
    },
    Preset {
        name: "Slack",
        apps: &["slack", "com.slack.slack"],
        buttons: &[],
        // Swipe up and down through channels; the ring's top opens search.
        gestures: &[
            (GestureSlot::Up, "key:Alt+Up"),
            (GestureSlot::Down, "key:Alt+Down"),
        ],
        ring: &[(RingSlot::Up, "key:Ctrl+K")],
    },
];

fn fits(pattern: &str, app_id: &str) -> bool {
    let p = pattern.to_ascii_lowercase();
    let a = app_id.trim().to_ascii_lowercase();
    let a = a.strip_suffix(".desktop").unwrap_or(&a);
    let last = |s: &str| s.rsplit('.').next().unwrap_or(s).to_string();
    p == a || last(&p) == a || last(a) == p
}

/// The preset for an app id, if HeyMouse has one.
pub fn for_app(app_id: &str) -> Option<&'static Preset> {
    PRESETS
        .iter()
        .find(|p| p.apps.iter().any(|pattern| fits(pattern, app_id)))
}

impl Preset {
    /// The preset as edits on a profile, so they are checked like any other.
    pub fn edits(&self, profile: &str) -> Vec<Edit> {
        let p = || profile.to_string();
        let b = |s: &str| Some(s.to_string());
        let buttons = self.buttons.iter().map(|(slot, s)| Edit::Button {
            profile: p(),
            slot: *slot,
            binding: b(s),
        });
        let gestures = self.gestures.iter().map(|(slot, s)| Edit::Gesture {
            profile: p(),
            slot: *slot,
            binding: b(s),
        });
        let ring = self.ring.iter().map(|(slot, s)| Edit::Ring {
            profile: p(),
            slot: *slot,
            binding: b(s),
        });
        buttons.chain(gestures).chain(ring).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_find_their_preset() {
        assert_eq!(for_app("firefox").unwrap().name, "Browser");
        assert_eq!(for_app("org.mozilla.firefox").unwrap().name, "Browser");
        assert_eq!(for_app("Google-chrome").unwrap().name, "Browser");
        assert_eq!(for_app("code.desktop").unwrap().name, "VS Code");
        assert_eq!(for_app("org.gnome.Ptyxis").unwrap().name, "Terminal");
        assert_eq!(for_app("slack").unwrap().name, "Slack");
        assert!(for_app("org.gnome.Nautilus").is_none());
        assert!(for_app("").is_none());
    }

    #[test]
    fn every_preset_applies_cleanly() {
        for preset in PRESETS {
            let mut c = heymouse_config::Config::default();
            crate::edit::apply(
                &mut c,
                Edit::AddProfile {
                    name: preset.name.into(),
                    matches: preset.apps[0].into(),
                },
            )
            .unwrap_or_else(|e| panic!("{}: {e}", preset.name));
            let p = c
                .profiles
                .values()
                .find(|p| p.matches == preset.apps[0])
                .unwrap();
            let changed = p.buttons.len() + p.gestures.len() + p.ring.len();
            assert_eq!(
                changed,
                preset.buttons.len() + preset.gestures.len() + preset.ring.len(),
                "{}",
                preset.name
            );
        }
    }
}
