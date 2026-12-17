//! The HeyMouse settings file.
//!
//! One TOML file per user, at `$XDG_CONFIG_HOME/heymouse/config.toml`
//! (usually `~/.config/heymouse/config.toml`). The service owns it: the app
//! and the CLI ask the service to change it rather than writing it
//! themselves.
//!
//! The file starts with `version = 1`. A missing key takes its default, so
//! a file only needs the settings someone changed. A file from a newer
//! HeyMouse is never overwritten by an older one: see [`LoadError::TooNew`].
//!
//! Defaults match the app design: 1,600 DPI, SmartShift scrolling, haptics
//! Medium, the action ring on the haptic panel and gestures on the gesture
//! button.

mod binding;
mod file;
mod matching;
mod profiles;
mod schema;

pub use binding::{Binding, ParseBindingError};
pub use file::{default_path, load, load_or_default, save, LoadError};
pub use profiles::{ButtonSlot, GestureSlot, ProfileError, RingSlot};
pub use schema::{
    Config, HapticEvent, HapticEvents, HapticPattern, HapticStrength, Haptics, KnownDevice,
    Pointer, Profile, ProfileKind, Scroll, ScrollMode, ThumbWheel, ALL_APPS, CURRENT_VERSION,
};
