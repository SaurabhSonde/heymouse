//! What the service knows, shared between the device loop and the D-Bus
//! interface.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use heymouse_config::{Config, LoadError};

/// A mouse the service is talking to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Stable while connected: the hidraw node and slot, like `hidraw3/2`.
    pub id: String,
    pub name: String,
    /// "Bolt receiver", "Unifying receiver", "Bluetooth" or "USB".
    pub connection: String,
    /// Percent, when the mouse reports it.
    pub battery: Option<u8>,
}

/// The app or website in front, as a desktop bridge last reported it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Focus {
    /// Which bridge said so, like `gnome-shell` or `x11`.
    pub source: String,
    /// App id or window class.
    pub app_id: String,
    /// Host name, when a browser bridge reports a site. Empty otherwise.
    pub site: String,
}

#[derive(Debug)]
pub struct State {
    pub path: PathBuf,
    pub config: Config,
    pub devices: Vec<DeviceInfo>,
    pub focus: Focus,
    /// Other Logitech tools running now, which would fight over the mouse.
    pub conflicts: Vec<String>,
}

impl State {
    /// Checks and saves new settings text. On success the new settings
    /// are in `self.config` and on disk; on failure nothing changed.
    pub fn set_config_text(&mut self, text: &str) -> Result<(), LoadError> {
        let config = Config::from_toml(text)?;
        heymouse_config::save(&self.path, &config)?;
        self.config = config;
        Ok(())
    }

    pub fn upsert_device(&mut self, info: DeviceInfo) -> bool {
        match self.devices.iter_mut().find(|d| d.id == info.id) {
            Some(d) if *d == info => false,
            Some(d) => {
                *d = info;
                true
            }
            None => {
                self.devices.push(info);
                true
            }
        }
    }

    /// Removes devices whose id starts with `prefix`. Returns true if any
    /// went.
    pub fn remove_devices(&mut self, prefix: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|d| !d.id.starts_with(prefix));
        self.devices.len() != before
    }
}

#[derive(Debug, Clone)]
pub struct Shared(Arc<Mutex<State>>);

impl Shared {
    pub fn new(state: State) -> Self {
        Shared(Arc::new(Mutex::new(state)))
    }

    /// Locks the state. A panic while holding the lock doesn't make the
    /// data invalid here, so a poisoned lock is used as is.
    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(name: &str) -> State {
        let dir =
            std::env::temp_dir().join(format!("heymoused-shared-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        State {
            path: dir.join("config.toml"),
            config: Config::default(),
            devices: Vec::new(),
            focus: Focus::default(),
            conflicts: Vec::new(),
        }
    }

    #[test]
    fn set_config_saves_good_text_and_refuses_bad() {
        let mut s = state("set");
        s.set_config_text("[pointer]\ndpi = 800\n").unwrap();
        assert_eq!(s.config.pointer.dpi, 800);
        assert!(std::fs::read_to_string(&s.path)
            .unwrap()
            .contains("dpi = 800"));
        assert!(s.set_config_text("[pointer]\ndpi = 1\n").is_err());
        assert_eq!(s.config.pointer.dpi, 800);
        let _ = std::fs::remove_dir_all(s.path.parent().unwrap());
    }

    #[test]
    fn devices_come_and_go() {
        let mut s = state("devices");
        let d = |id: &str, battery| DeviceInfo {
            id: id.into(),
            name: "MX Master 4".into(),
            connection: "Bolt receiver".into(),
            battery,
        };
        assert!(s.upsert_device(d("hidraw3/2", Some(80))));
        assert!(!s.upsert_device(d("hidraw3/2", Some(80))));
        assert!(s.upsert_device(d("hidraw3/2", Some(79))));
        assert!(s.upsert_device(d("hidraw5/255", None)));
        assert!(s.remove_devices("hidraw3/"));
        assert_eq!(s.devices.len(), 1);
        assert!(!s.remove_devices("hidraw3/"));
    }
}
