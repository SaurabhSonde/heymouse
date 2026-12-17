//! The service's settings, read and summed up for the screens.
//!
//! The service hands its settings over as the text of its settings file
//! (`GetConfig`). This reads that text with the same `heymouse-config` crate
//! the service uses, so the window and the service never disagree on what a
//! setting means.

use heymouse_config::{ButtonSlot, Config, GestureSlot, RingSlot, ScrollMode};
use serde::Serialize;

/// The buttons in the order the Overview numbers them, after left click.
/// The control ids are the HID++ ones the service reports in
/// `ButtonPressed` (see crates/heymoused/src/buttons.rs). The thumb wheel
/// isn't a button, so it has none.
pub const BUTTONS: [(ButtonSlot, Option<u16>); 8] = [
    (ButtonSlot::Right, Some(0x0051)),
    (ButtonSlot::Middle, Some(0x0052)),
    (ButtonSlot::ModeShift, Some(0x00C4)),
    (ButtonSlot::ThumbWheel, None),
    (ButtonSlot::Forward, Some(0x0056)),
    (ButtonSlot::Back, Some(0x0053)),
    (ButtonSlot::HapticPanel, Some(0x01A0)),
    (ButtonSlot::Gesture, Some(0x00C3)),
];

const GESTURES: [GestureSlot; 5] = [
    GestureSlot::Press,
    GestureSlot::Up,
    GestureSlot::Down,
    GestureSlot::Left,
    GestureSlot::Right,
];

/// One changeable button and what it does in the profile in use.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Button {
    /// The settings file's name for it, such as `haptic-panel`.
    pub slot: String,
    pub control: Option<u16>,
    /// What it does, worded for people. Empty when nothing is set.
    pub action: String,
}

/// What the Overview shows about the settings.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub dpi: u16,
    /// `smartshift`, `ratchet` or `free`.
    pub scroll_mode: String,
    /// `off`, `subtle`, `medium` or `strong`.
    pub haptics: String,
    /// Profiles besides All apps.
    pub app_profiles: usize,
    pub app_names: Vec<String>,
    /// Ring slots with something on them.
    pub ring_slots: usize,
    /// Gesture directions with something on them.
    pub gestures: usize,
    pub buttons: Vec<Button>,
}

fn wire<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Sums up `config` as seen from profile `profile` (an id from
/// `GetActiveProfile`; an unknown one reads as All apps).
pub fn summarize(config: &Config, profile: &str) -> Summary {
    let mode = match config.scroll.mode {
        ScrollMode::SmartShift => "smartshift",
        ScrollMode::Ratchet => "ratchet",
        ScrollMode::Free => "free",
    };
    let app_names: Vec<String> = config
        .profiles
        .iter()
        .filter(|(id, _)| id.as_str() != heymouse_config::ALL_APPS)
        .map(|(_, p)| p.name.clone())
        .collect();
    Summary {
        dpi: config.pointer.dpi,
        scroll_mode: mode.into(),
        haptics: wire(&config.haptics.strength),
        app_profiles: app_names.len(),
        app_names,
        ring_slots: RingSlot::ALL
            .iter()
            .filter(|s| config.ring(profile, **s).is_some())
            .count(),
        gestures: GESTURES
            .iter()
            .filter(|s| config.gesture(profile, **s).is_some())
            .count(),
        buttons: BUTTONS
            .iter()
            .map(|(slot, control)| Button {
                slot: wire(slot),
                control: *control,
                action: config
                    .button(profile, *slot)
                    .map(|b| b.label())
                    .unwrap_or_default(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_sum_up() {
        let s = summarize(&Config::default(), "all");
        assert_eq!(s.dpi, 1600);
        assert_eq!(s.scroll_mode, "smartshift");
        assert_eq!(s.haptics, "medium");
        assert_eq!(s.app_profiles, 0);
        assert_eq!(s.buttons.len(), 8);
        assert_eq!(s.buttons[0].slot, "right");
        assert_eq!(s.buttons[6].slot, "haptic-panel");
        assert_eq!(s.buttons[3].control, None);
    }

    #[test]
    fn an_unknown_profile_reads_as_all_apps() {
        let c = Config::default();
        assert_eq!(summarize(&c, "nope"), summarize(&c, "all"));
    }

    #[test]
    fn file_text_round_trips() {
        let text = Config::default().to_toml();
        let back = Config::from_toml(&text).expect("default settings read back");
        assert_eq!(summarize(&back, "all").dpi, 1600);
    }
}
