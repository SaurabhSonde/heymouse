//! The service's D-Bus interface, `app.heymouse.Daemon1`, on the session
//! bus at `/app/heymouse/Daemon1`.
//!
//! The settings app and the desktop bridges only talk to the service
//! through this. The session bus is per user, so only the logged-in
//! user's own programs can reach it.
//!
//! Methods:
//! - `ListDevices() -> a(sssi)`: id, name, connection, battery percent
//!   (-1 when unknown) for each mouse.
//! - `GetConfig() -> s`: the settings file's text.
//! - `SetConfig(s)`: checks, saves and applies new settings text. Refused
//!   with `InvalidArgs` and the reason if it doesn't check out.
//! - `ReportFocus(source s, app_id s, site s)`: a bridge saying which app
//!   (and website, if any) is in front.
//! - `GetFocus() -> (sss)`.
//! - `GetActiveProfile() -> (ss)`: id and name of the profile in use,
//!   chosen from the focus: a site profile, then an app profile, then All
//!   apps.
//! - `RecentApps() -> as`: apps that came to the front since the service
//!   started, newest first, for adding a profile.
//! - `PlayHaptic(s)`: play one tap pattern, like `double-tick`, on every
//!   mouse with a haptic panel.
//!
//! Properties: `Version` (s), `Conflicts` (as: other Logitech tools running
//! now).
//!
//! Signals: `DevicesChanged()`, `ConfigChanged()`, `FocusChanged(s, s)`,
//! `ActiveProfileChanged(s, s)`,
//! `ButtonPressed(s, q, b)` (device id, control id, pressed) for every
//! press and release of a diverted button, and, for a mouse connected
//! directly, of left click (0x50), right, middle, back and forward, and
//! for the time a wheel turns (0xF001 the main wheel, 0xF002 the thumb
//! wheel; not real control ids), and for the GNOME extension
//! the action ring signals:
//! - `ShowRing(as)`: open the ring at the pointer. Eight labels, the first
//!   for the top slot and then clockwise; an empty label is an empty slot.
//! - `HighlightRingSlot(i)`: light slot 0 to 7, or none with -1.
//! - `PinRing()`: the ring's button was tapped, so the ring stays open.
//!   The extension takes the pointer and keyboard until a slot is picked
//!   or the ring is closed, and reports which with `RingPick`.
//! - `HideRing()`: close it. If a slot is lit, the extension shows it as
//!   the one that ran.
//! - `Overview(b)`: open (true) or close (false) GNOME's window overview,
//!   for the `overview:show` and `overview:hide` actions. Opening it when
//!   it's open, or closing it when it's closed, does nothing.
//!
//! For a pinned ring, the extension calls:
//! - `RingHover(i)`: the pointer moved onto slot 0 to 7 (a haptic tick).
//! - `RingPick(i)`: run slot 0 to 7, or -1 for closed without a pick. The
//!   service only runs a slot while its ring is pinned, and only the
//!   action already set for that slot.
//!
//! The extension reports focus with the source `gnome-shell`.

use std::sync::mpsc::Sender;

use zbus::blocking::connection;
use zbus::fdo::{self, RequestNameFlags, RequestNameReply};
use zbus::object_server::SignalEmitter;

use crate::mouse_buttons::RingSignal;
use crate::shared::{ActiveProfile, Focus, Shared};
use heymouse_config::HapticPattern;

pub const NAME: &str = "app.heymouse.Daemon1";
pub const PATH: &str = "/app/heymouse/Daemon1";
pub const INTERFACE: &str = "app.heymouse.Daemon1";

/// Settings text bigger than this is refused.
const MAX_CONFIG_BYTES: usize = 1 << 20;
/// App ids and host names longer than this are refused.
const MAX_FOCUS_BYTES: usize = 512;

/// Work the interface hands to the device loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// The settings changed through D-Bus: send them to the mice.
    Reapply,
    FocusChanged,
    /// A pinned ring's slot was picked, or the ring closed (`None`).
    RingPick(Option<usize>),
    /// The pointer moved onto a pinned ring's slot.
    RingHover(usize),
    /// The app's "Feel it on your mouse": play this pattern once.
    PlayHaptic(HapticPattern),
}

/// A pattern by its name in the settings file, like `double-tick`.
fn haptic_pattern(name: &str) -> Option<HapticPattern> {
    use serde::de::value::{Error, StrDeserializer};
    use serde::Deserialize;
    HapticPattern::deserialize(StrDeserializer::<Error>::new(name)).ok()
}

/// A slot number from the extension: 0 to 7, or `None` for anything else.
fn ring_slot(i: i32) -> Option<usize> {
    usize::try_from(i)
        .ok()
        .filter(|&s| s < heymouse_actions::RING_SLOTS)
}

pub struct Daemon {
    shared: Shared,
    commands: Sender<Command>,
}

impl Daemon {
    pub fn new(shared: Shared, commands: Sender<Command>) -> Self {
        Daemon { shared, commands }
    }
}

fn focus_field(name: &str, value: &str) -> fdo::Result<()> {
    if value.len() > MAX_FOCUS_BYTES || value.chars().any(char::is_control) {
        return Err(fdo::Error::InvalidArgs(format!(
            "{name} must be under {MAX_FOCUS_BYTES} bytes with no control characters"
        )));
    }
    Ok(())
}

#[zbus::interface(name = "app.heymouse.Daemon1")]
impl Daemon {
    #[zbus(property)]
    fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    #[zbus(property)]
    fn conflicts(&self) -> Vec<String> {
        self.shared.lock().conflicts.clone()
    }

    fn list_devices(&self) -> Vec<(String, String, String, i32)> {
        self.shared
            .lock()
            .devices
            .iter()
            .map(|d| {
                (
                    d.id.clone(),
                    d.name.clone(),
                    d.connection.clone(),
                    d.battery.map_or(-1, i32::from),
                )
            })
            .collect()
    }

    fn get_config(&self) -> String {
        self.shared.lock().config.to_toml()
    }

    fn set_config(&self, text: String) -> fdo::Result<()> {
        if text.len() > MAX_CONFIG_BYTES {
            return Err(fdo::Error::InvalidArgs("settings text is too long".into()));
        }
        self.shared
            .lock()
            .set_config_text(&text)
            .map_err(|e| fdo::Error::InvalidArgs(e.to_string()))?;
        // The loop may be gone if the service is stopping; nothing to do then.
        let _ = self.commands.send(Command::Reapply);
        Ok(())
    }

    fn report_focus(&self, source: String, app_id: String, site: String) -> fdo::Result<()> {
        focus_field("source", &source)?;
        focus_field("app_id", &app_id)?;
        focus_field("site", &site)?;
        let focus = Focus {
            source,
            app_id,
            site,
        };
        if self.shared.lock().set_focus(focus) {
            let _ = self.commands.send(Command::FocusChanged);
        }
        Ok(())
    }

    fn get_focus(&self) -> (String, String, String) {
        let f = self.shared.lock().focus.clone();
        (f.source, f.app_id, f.site)
    }

    /// Apps that came to the front since the service started, newest
    /// first, as their app ids or window classes.
    fn recent_apps(&self) -> Vec<String> {
        self.shared.lock().recent_apps.clone()
    }

    fn ring_pick(&self, slot: i32) {
        let _ = self.commands.send(Command::RingPick(ring_slot(slot)));
    }

    /// Plays a haptic pattern once on the connected mice, so the app can
    /// let you feel it. Does nothing on a mouse without a haptic motor.
    fn play_haptic(&self, pattern: String) -> fdo::Result<()> {
        let p = haptic_pattern(&pattern).ok_or_else(|| {
            fdo::Error::InvalidArgs(format!("no haptic pattern called {pattern:.40}"))
        })?;
        let _ = self.commands.send(Command::PlayHaptic(p));
        Ok(())
    }

    fn ring_hover(&self, slot: i32) {
        if let Some(s) = ring_slot(slot) {
            let _ = self.commands.send(Command::RingHover(s));
        }
    }

    /// The profile in use now: its id and its name.
    fn get_active_profile(&self) -> (String, String) {
        let a = self.shared.lock().active.clone();
        (a.id, a.name)
    }

    #[zbus(signal)]
    async fn devices_changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn config_changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn focus_changed(
        emitter: &SignalEmitter<'_>,
        app_id: &str,
        site: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn active_profile_changed(
        emitter: &SignalEmitter<'_>,
        id: &str,
        name: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn button_pressed(
        emitter: &SignalEmitter<'_>,
        device: &str,
        control: u16,
        pressed: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn show_ring(emitter: &SignalEmitter<'_>, labels: Vec<String>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn highlight_ring_slot(emitter: &SignalEmitter<'_>, slot: i32) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn pin_ring(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn hide_ring(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn overview(emitter: &SignalEmitter<'_>, show: bool) -> zbus::Result<()>;
}

#[derive(Debug)]
pub enum StartError {
    Bus(zbus::Error),
    /// Another heymoused already has the name.
    AlreadyRunning,
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Bus(e) => write!(f, "D-Bus isn't available: {e}"),
            StartError::AlreadyRunning => write!(f, "another heymoused is already running"),
        }
    }
}

impl From<zbus::Error> for StartError {
    fn from(e: zbus::Error) -> Self {
        StartError::Bus(e)
    }
}

/// The service's connection to the session bus.
pub struct Bus {
    conn: zbus::blocking::Connection,
}

impl Bus {
    /// Connects, publishes the interface and takes the bus name. Fails if
    /// there is no session bus or another heymoused already has the name;
    /// it never takes the name from a running one, and never lets another
    /// take it.
    pub fn start(shared: Shared, commands: Sender<Command>) -> Result<Bus, StartError> {
        let conn = connection::Builder::session()?
            .serve_at(PATH, Daemon::new(shared, commands))?
            .build()?;
        // zbus reports a taken name either as a reply or as NameTaken.
        match conn.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into()) {
            Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => Ok(Bus { conn }),
            Ok(_) | Err(zbus::Error::NameTaken) => Err(StartError::AlreadyRunning),
            Err(e) => Err(e.into()),
        }
    }

    fn emit<B>(&self, member: &str, body: &B)
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
    {
        if let Err(e) = self
            .conn
            .emit_signal(None::<()>, PATH, INTERFACE, member, body)
        {
            eprintln!("could not send {member} on D-Bus: {e}");
        }
    }

    pub fn devices_changed(&self) {
        self.emit("DevicesChanged", &());
    }

    pub fn config_changed(&self) {
        self.emit("ConfigChanged", &());
    }

    pub fn active_profile_changed(&self, active: &ActiveProfile) {
        self.emit(
            "ActiveProfileChanged",
            &(active.id.as_str(), active.name.as_str()),
        );
    }

    pub fn button_pressed(&self, device: &str, control: u16, pressed: bool) {
        self.emit("ButtonPressed", &(device, control, pressed));
    }

    /// Tells the GNOME extension what to draw for the action ring, or to
    /// open or close the window overview.
    pub fn ring(&self, signal: &RingSignal) {
        match signal {
            RingSignal::Show(labels) => self.emit("ShowRing", &(labels.clone(),)),
            RingSignal::Highlight(slot) => self.emit("HighlightRingSlot", &(*slot,)),
            RingSignal::Pin => self.emit("PinRing", &()),
            RingSignal::Hide => self.emit("HideRing", &()),
            RingSignal::Overview(show) => self.emit("Overview", &(*show,)),
        }
    }

    pub fn focus_changed(&self, focus: &Focus) {
        self.emit(
            "FocusChanged",
            &(focus.app_id.as_str(), focus.site.as_str()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn haptic_patterns_by_their_file_names() {
        assert_eq!(haptic_pattern("tick"), Some(HapticPattern::Tick));
        assert_eq!(
            haptic_pattern("double-tick"),
            Some(HapticPattern::DoubleTick)
        );
        assert_eq!(haptic_pattern("ramp-up"), Some(HapticPattern::RampUp));
        assert_eq!(haptic_pattern("heartbeat"), Some(HapticPattern::Heartbeat));
        assert_eq!(haptic_pattern("DoubleTick"), None);
        assert_eq!(haptic_pattern(""), None);
        assert_eq!(haptic_pattern("tick; rm"), None);
    }

    #[test]
    fn ring_slots_from_the_extension_are_checked() {
        assert_eq!(ring_slot(0), Some(0));
        assert_eq!(ring_slot(7), Some(7));
        assert_eq!(ring_slot(8), None);
        assert_eq!(ring_slot(-1), None);
        assert_eq!(ring_slot(i32::MIN), None);
    }

    #[test]
    fn focus_fields_are_checked() {
        assert!(focus_field("app_id", "org.gnome.Ptyxis").is_ok());
        assert!(focus_field("app_id", "a\nb").is_err());
        assert!(focus_field("site", &"x".repeat(600)).is_err());
    }
}
