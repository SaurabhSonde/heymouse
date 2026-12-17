//! The thin layer between the window and the HeyMouse service.
//!
//! Everything the settings app shows comes from the service over its D-Bus
//! interface, `app.heymouse.Daemon1` on the session bus. This module only
//! reads from it and forwards its signals to the window as events. It never
//! talks to the mouse itself: the service owns the mouse.

use futures_util::StreamExt;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use zbus::{fdo, proxy, Connection};

pub const NAME: &str = "app.heymouse.Daemon1";

#[proxy(
    interface = "app.heymouse.Daemon1",
    default_service = "app.heymouse.Daemon1",
    default_path = "/app/heymouse/Daemon1"
)]
pub trait Daemon {
    #[zbus(property)]
    fn version(&self) -> zbus::Result<String>;

    #[zbus(property)]
    fn conflicts(&self) -> zbus::Result<Vec<String>>;

    fn list_devices(&self) -> zbus::Result<Vec<(String, String, String, i32)>>;

    fn get_active_profile(&self) -> zbus::Result<(String, String)>;

    fn get_config(&self) -> zbus::Result<String>;

    fn set_config(&self, text: &str) -> zbus::Result<()>;

    fn play_haptic(&self, pattern: &str) -> zbus::Result<()>;

    fn recent_apps(&self) -> zbus::Result<Vec<String>>;

    fn get_focus(&self) -> zbus::Result<(String, String, String)>;

    #[zbus(signal)]
    fn devices_changed(&self) -> zbus::Result<()>;

    #[zbus(signal)]
    fn config_changed(&self) -> zbus::Result<()>;

    #[zbus(signal)]
    fn active_profile_changed(&self, id: String, name: String) -> zbus::Result<()>;

    #[zbus(signal)]
    fn button_pressed(&self, device: String, control: u16, pressed: bool) -> zbus::Result<()>;
}

/// A mouse the service has open.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    /// How it is connected, as the service words it ("Bluetooth", "Bolt").
    pub connection: String,
    /// 0 to 100, or `None` when the mouse hasn't said.
    pub battery: Option<u8>,
}

impl Device {
    fn from_wire((id, name, connection, battery): (String, String, String, i32)) -> Device {
        Device {
            id,
            name,
            connection,
            battery: u8::try_from(battery).ok().filter(|b| *b <= 100),
        }
    }
}

/// What the window needs to draw itself.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// The service is on the session bus.
    pub running: bool,
    pub version: String,
    pub devices: Vec<Device>,
    /// Other Logitech tools running now, such as Solaar.
    pub conflicts: Vec<String>,
    /// Name of the profile in use.
    pub active_profile: String,
}

/// Why something went wrong, worded for the window.
#[derive(Debug, Serialize)]
pub struct Problem(String);

impl Problem {
    pub fn new(message: &str) -> Problem {
        Problem(message.into())
    }
}

impl From<zbus::Error> for Problem {
    fn from(e: zbus::Error) -> Self {
        Problem(e.to_string())
    }
}

impl From<fdo::Error> for Problem {
    fn from(e: fdo::Error) -> Self {
        Problem(e.to_string())
    }
}

async fn is_running(bus: &Connection) -> Result<bool, Problem> {
    let dbus = fdo::DBusProxy::new(bus).await?;
    Ok(dbus
        .name_has_owner(NAME.try_into().map_err(zbus::Error::from)?)
        .await?)
}

/// Asks D-Bus to start the service if it isn't running. With the package
/// installed this starts it through systemd (or directly where there is no
/// systemd user session); running from source there is nothing to start,
/// and the answer is just "not running" as before.
pub async fn start(bus: &Connection) {
    if matches!(is_running(bus).await, Ok(true)) {
        return;
    }
    let Ok(dbus) = fdo::DBusProxy::new(bus).await else {
        return;
    };
    if let Ok(name) = NAME.try_into() {
        let _ = dbus.start_service_by_name(name, 0).await;
    }
}

/// Reads everything at once. When the service isn't running this is an
/// empty snapshot with `running: false`, not an error.
pub async fn snapshot(bus: &Connection) -> Result<Snapshot, Problem> {
    if !is_running(bus).await? {
        return Ok(Snapshot::default());
    }
    let daemon = DaemonProxy::new(bus).await?;
    let devices = daemon
        .list_devices()
        .await?
        .into_iter()
        .map(Device::from_wire)
        .collect();
    let (_, active_profile) = daemon.get_active_profile().await?;
    Ok(Snapshot {
        running: true,
        version: daemon.version().await.unwrap_or_default(),
        devices,
        conflicts: daemon.conflicts().await.unwrap_or_default(),
        active_profile,
    })
}

/// Who tells the service which app is in front ("gnome-shell", "x11"), or
/// an empty string when nobody has yet. Empty while the service is off.
pub async fn focus_source(bus: &Connection) -> String {
    if !is_running(bus).await.unwrap_or(false) {
        return String::new();
    }
    match DaemonProxy::new(bus).await {
        Ok(d) => d.get_focus().await.map(|f| f.0).unwrap_or_default(),
        Err(_) => String::new(),
    }
}

/// The service's settings summed up for the Overview, from the profile in
/// use. `None` when the service isn't running.
pub async fn summary(bus: &Connection) -> Result<Option<crate::settings::Summary>, Problem> {
    if !is_running(bus).await? {
        return Ok(None);
    }
    let daemon = DaemonProxy::new(bus).await?;
    let config = read_config(&daemon).await?;
    let (profile, _) = daemon.get_active_profile().await?;
    Ok(Some(crate::settings::summarize(&config, &profile)))
}

async fn read_config(daemon: &DaemonProxy<'_>) -> Result<heymouse_config::Config, Problem> {
    let text = daemon.get_config().await?;
    heymouse_config::Config::from_toml(&text)
        .map_err(|e| Problem(format!("couldn't read the service's settings: {e}")))
}

/// The whole settings file for the screens that change it. `None` when the
/// service isn't running.
pub async fn settings(bus: &Connection) -> Result<Option<crate::edit::Settings>, Problem> {
    if !is_running(bus).await? {
        return Ok(None);
    }
    let daemon = DaemonProxy::new(bus).await?;
    let config = read_config(&daemon).await?;
    let (profile, _) = daemon.get_active_profile().await?;
    Ok(Some(crate::edit::settings(config, profile)))
}

/// Makes one change on the service's latest settings and hands them back.
/// Returns the settings as they are now, so the window can show the change
/// at once.
pub async fn edit(
    bus: &Connection,
    edit: crate::edit::Edit,
) -> Result<crate::edit::Settings, Problem> {
    if !is_running(bus).await? {
        return Err(Problem(
            "HeyMouse isn't running, so nothing was changed.".into(),
        ));
    }
    let daemon = DaemonProxy::new(bus).await?;
    let mut config = read_config(&daemon).await?;
    crate::edit::apply(&mut config, edit).map_err(Problem)?;
    daemon.set_config(&config.to_toml()).await?;
    let (profile, _) = daemon.get_active_profile().await?;
    Ok(crate::edit::settings(config, profile))
}

/// Asks the service to play one tap pattern on every connected mouse with a
/// haptic panel, at the strength in the settings.
pub async fn play_haptic(bus: &Connection, pattern: &str) -> Result<(), Problem> {
    if !is_running(bus).await? {
        return Err(Problem("HeyMouse isn't running.".into()));
    }
    DaemonProxy::new(bus).await?.play_haptic(pattern).await?;
    Ok(())
}

/// Every app with a launcher, for adding a profile: which already have
/// one, and which came to the front lately.
pub async fn installed_apps(bus: &Connection) -> Result<Vec<crate::apps::App>, Problem> {
    if !is_running(bus).await? {
        return Err(Problem("HeyMouse isn't running.".into()));
    }
    let daemon = DaemonProxy::new(bus).await?;
    let recent = daemon.recent_apps().await.unwrap_or_default();
    let source = daemon.get_focus().await.map(|f| f.0).unwrap_or_default();
    let config = read_config(&daemon).await?;
    // Reading a few hundred small files: off the async workers.
    tauri::async_runtime::spawn_blocking(move || crate::apps::installed(&recent, &config, &source))
        .await
        .map_err(|e| Problem(format!("The app list couldn't be read: {e}")))
}

/// Sent to the window as `heymouse://button` when a diverted button on the
/// mouse goes down or up, so a screen can light it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ButtonEvent {
    pub device: String,
    pub control: u16,
    pub pressed: bool,
}

/// Event the window refetches the snapshot on.
pub const CHANGED: &str = "heymouse://changed";
pub const BUTTON: &str = "heymouse://button";

/// Forwards the service's signals to the window until the bus closes. The
/// service coming and going counts as a change too.
pub async fn forward_signals(app: AppHandle, bus: Connection) -> Result<(), Problem> {
    let daemon = DaemonProxy::builder(&bus)
        // Don't read properties up front: the service may not be running.
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await?;
    let dbus = fdo::DBusProxy::new(&bus).await?;

    let mut owner = dbus
        .receive_name_owner_changed_with_args(&[(0, NAME)])
        .await?;
    let mut devices = daemon.receive_devices_changed().await?;
    let mut config = daemon.receive_config_changed().await?;
    let mut profile = daemon.receive_active_profile_changed().await?;
    let mut buttons = daemon.receive_button_pressed().await?;
    // The top bar menu's battery has no signal of its own: reread it every
    // minute, and once now for its first lines.
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
    // Opening the app starts the service, now that its coming up is watched.
    start(&bus).await;

    loop {
        let changed = tokio::select! {
            _ = tick.tick() => {
                crate::tray::refresh(&app, &bus).await;
                continue;
            }
            Some(_) = owner.next() => "service",
            Some(_) = devices.next() => "devices",
            Some(_) = config.next() => "config",
            Some(_) = profile.next() => "profile",
            Some(signal) = buttons.next() => {
                if let Ok(args) = signal.args() {
                    let _ = app.emit(BUTTON, ButtonEvent {
                        device: args.device().clone(),
                        control: *args.control(),
                        pressed: *args.pressed(),
                    });
                }
                continue;
            }
            else => return Ok(()),
        };
        let _ = app.emit(CHANGED, changed);
        crate::tray::refresh(&app, &bus).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_outside_0_to_100_reads_as_unknown() {
        let d = |b| Device::from_wire(("1".into(), "M".into(), "Bluetooth".into(), b));
        assert_eq!(d(-1).battery, None);
        assert_eq!(d(101).battery, None);
        assert_eq!(d(0).battery, Some(0));
        assert_eq!(d(85).battery, Some(85));
    }
}
