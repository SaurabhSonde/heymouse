//! The settings and their defaults.
//!
//! Every struct has `#[serde(default)]`, so a key missing from the file
//! takes the default below.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::binding::{b, Binding};
use crate::profiles::{ButtonSlot, GestureSlot, RingSlot};

/// The schema version this HeyMouse writes.
pub const CURRENT_VERSION: u32 = 2;

/// The profile every other profile falls back to.
pub const ALL_APPS: &str = "all";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub pointer: Pointer,
    pub scroll: Scroll,
    pub thumb_wheel: ThumbWheel,
    pub haptics: Haptics,
    /// By id. `all` is always there; [`Config::validate`] puts it back.
    pub profiles: BTreeMap<String, Profile>,
    /// Mice this computer has seen, newest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<KnownDevice>,
}

impl Default for Config {
    fn default() -> Self {
        let mut profiles = BTreeMap::new();
        profiles.insert(ALL_APPS.to_string(), Profile::all_apps());
        Config {
            version: CURRENT_VERSION,
            pointer: Pointer::default(),
            scroll: Scroll::default(),
            thumb_wheel: ThumbWheel::default(),
            haptics: Haptics::default(),
            profiles,
            devices: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pointer {
    /// Pointer speed. If the mouse doesn't offer this exact value, the
    /// nearest one it offers is used.
    pub dpi: u16,
    /// The desktop's pointer acceleration. The desktop keeps this itself
    /// and the app changes it there; it is kept here too so it can sync.
    /// The service never sends it anywhere.
    pub acceleration: bool,
}

impl Default for Pointer {
    fn default() -> Self {
        Pointer {
            dpi: 1600,
            acceleration: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScrollMode {
    /// Clicks, and spins freely when flicked.
    SmartShift,
    /// Always clicks.
    Ratchet,
    /// Always spins freely.
    Free,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scroll {
    pub mode: ScrollMode,
    /// How hard a flick switches to free spin in SmartShift mode, 1 to 50
    /// (the app's slider). Lower is easier.
    pub smartshift_threshold: u8,
    /// Natural scrolling: content follows the finger.
    pub natural: bool,
    /// Scroll speed, 1 to 100. 60 is the wheel's own speed; other values
    /// make the service scroll for the wheel (see heymoused's wheels
    /// module), from a quarter as far at 1 to three times at 100.
    pub speed: u8,
    /// Scroll in fine steps rather than a line at a time.
    pub smooth: bool,
}

impl Default for Scroll {
    fn default() -> Self {
        Scroll {
            mode: ScrollMode::SmartShift,
            smartshift_threshold: 12,
            natural: false,
            speed: 60,
            smooth: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThumbWheel {
    /// 1 to 100. 50 is the wheel's own speed; other values make the
    /// service scroll for it, from a quarter at 1 to three times at 100.
    pub speed: u8,
    pub inverted: bool,
}

impl Default for ThumbWheel {
    fn default() -> Self {
        ThumbWheel {
            speed: 50,
            inverted: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HapticStrength {
    Off,
    Subtle,
    Medium,
    Strong,
}

/// The patterns the app offers. The service turns each into one or more
/// of the mouse's built-in waveforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HapticPattern {
    Tick,
    DoubleTick,
    Bump,
    Buzz,
    RampUp,
    Heartbeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HapticEvent {
    pub on: bool,
    pub pattern: HapticPattern,
}

impl HapticEvent {
    const fn new(on: bool, pattern: HapticPattern) -> Self {
        HapticEvent { on, pattern }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HapticEvents {
    pub ring: HapticEvent,
    pub gesture: HapticEvent,
    pub scroll_mode: HapticEvent,
    pub low_battery: HapticEvent,
    pub notifications: HapticEvent,
}

impl Default for HapticEvents {
    fn default() -> Self {
        use HapticPattern::*;
        HapticEvents {
            ring: HapticEvent::new(true, Tick),
            gesture: HapticEvent::new(true, DoubleTick),
            scroll_mode: HapticEvent::new(false, Bump),
            low_battery: HapticEvent::new(true, Heartbeat),
            notifications: HapticEvent::new(false, Tick),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Haptics {
    pub strength: HapticStrength,
    pub events: HapticEvents,
}

impl Default for Haptics {
    fn default() -> Self {
        Haptics {
            strength: HapticStrength::Medium,
            events: HapticEvents::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileKind {
    /// The fallback for every app.
    All,
    /// An app, matched by its app id or window class.
    App,
    /// A website inside a browser, matched by host name.
    Site,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub kind: ProfileKind,
    /// App id or window class for an app, host name for a site. Empty for
    /// All apps.
    #[serde(default, rename = "match", skip_serializing_if = "String::is_empty")]
    pub matches: String,
    /// The profile this one falls back to. All apps when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Only what this profile changes; the rest comes from its parent.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub buttons: BTreeMap<ButtonSlot, Binding>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gestures: BTreeMap<GestureSlot, Binding>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ring: BTreeMap<RingSlot, Binding>,
}

impl Profile {
    /// All apps, with every slot set as in the app design.
    pub fn all_apps() -> Profile {
        use ButtonSlot as B;
        use GestureSlot as G;
        use RingSlot as R;
        Profile {
            name: "All apps".into(),
            kind: ProfileKind::All,
            matches: String::new(),
            parent: None,
            buttons: [
                (B::Right, b("click:right")),
                (B::Middle, b("click:middle")),
                (B::ModeShift, b("scroll-mode")),
                (B::ThumbWheel, b("hscroll")),
                (B::Forward, b("click:forward")),
                (B::Back, b("click:back")),
                (B::HapticPanel, b("ring")),
                (B::Gesture, b("gestures")),
            ]
            .into(),
            gestures: [
                (G::Press, b("key:Super")),
                // Up opens the window overview and down closes it again,
                // so a swipe up and back lands where it started.
                (G::Up, b("overview:show")),
                (G::Down, b("overview:hide")),
                (G::Left, b("key:Super+PageUp")),
                (G::Right, b("key:Super+PageDown")),
            ]
            .into(),
            ring: [
                (R::Up, b("key:Super")),
                (R::UpRight, b("key:Print")),
                (R::Right, b("key:Super+PageDown")),
                (R::DownRight, b("media:play-pause")),
                (R::Down, b("media:mic-mute")),
                (R::DownLeft, b("key:Ctrl+C")),
                (R::Left, b("key:Super+PageUp")),
                (R::UpLeft, b("key:Ctrl+V")),
            ]
            .into(),
        }
    }
}

/// A mouse this computer has seen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownDevice {
    /// The mouse's unit id, which stays the same across receivers and
    /// Bluetooth.
    pub id: String,
    pub name: String,
}
