//! What a HeyMouse button does when it is pressed.
//!
//! The mouse tells HeyMouse that a diverted button went down or up (see the
//! `hidpp` crate). This crate decides what that means and turns it into
//! ordinary Linux input events:
//!
//! - [`Action`] is one thing a button can do: a keyboard shortcut, a mouse
//!   click, a scroll step, a media key, a command, a profile switch, opening
//!   the action ring, or nothing.
//! - [`Shortcut`] parses text like `Ctrl+Shift+T` or `Super+Left`.
//! - [`Runner`] presses an action when the button goes down and releases it
//!   when the button comes up, so holding a button mapped to `Shift` holds
//!   Shift. It writes to any [`InputSink`], which keeps it testable.
//! - [`UinputSink`] (Linux only) is the real sink: a virtual keyboard and
//!   mouse made through `/dev/uinput`. Because it works below X11 and
//!   Wayland, the events reach every app on both.
//! - [`GestureTracker`] turns movement while the gesture button is held into
//!   a tap or a swipe, and [`GestureActions`] says what each one does.
//! - [`RingTracker`] picks one of the action ring's eight slots from the
//!   movement while the ring's button is held.
//!
//! Key codes are physical key positions (Linux `KEY_*` codes), the same as a
//! real keyboard sends. On a non-QWERTY layout `Ctrl+Z` therefore presses
//! the key in the QWERTY Z position, which the desktop then reads through
//! the user's layout, exactly as it would for a real keyboard.

mod action;
mod command;
mod gesture;
pub mod keys;
mod output;
mod ring;
mod runner;
mod shortcut;
#[cfg(target_os = "linux")]
mod uinput;

pub use action::{Action, MediaKey, MouseButton, ParseActionError, ScrollDirection};
pub use command::spawn_command;
pub use gesture::{Gesture, GestureActions, GestureSettings, GestureTracker, SwipeDirection};
pub use keys::Key;
pub use output::{EventKind, InputSink, RawEvent, RecordingSink};
pub use ring::{RingSettings, RingTracker, RING_SLOTS};
pub use runner::{Effect, Runner};
pub use shortcut::{ParseShortcutError, Shortcut};
#[cfg(target_os = "linux")]
pub use uinput::{ctrl_z_was_ignored, keep_running_when_paused, UinputSink};
