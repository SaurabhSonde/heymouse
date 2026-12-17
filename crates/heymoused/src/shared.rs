//! What the service knows, shared between the device loop and the D-Bus
//! interface.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use heymouse_config::{Config, LoadError, ALL_APPS};

/// How many recent apps the service remembers.
pub const RECENT_APPS: usize = 16;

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

/// The profile in use now, chosen from the focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveProfile {
    pub id: String,
    pub name: String,
}

impl Default for ActiveProfile {
    fn default() -> Self {
        ActiveProfile {
            id: ALL_APPS.into(),
            name: "All apps".into(),
        }
    }
}

#[derive(Debug)]
pub struct State {
    pub path: PathBuf,
    pub config: Config,
    pub devices: Vec<DeviceInfo>,
    pub focus: Focus,
    /// Apps that came to the front since the service started, newest
    /// first, so the window can offer them when you add a profile.
    pub recent_apps: Vec<String>,
    /// Follows `focus` and `config`; see [`State::update_active_profile`].
    pub active: ActiveProfile,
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

    /// Picks the profile for the current focus: site, then app, then All
    /// apps. Call it after the focus or the settings change. Returns true
    /// when the profile, or its name, is different from before.
    pub fn update_active_profile(&mut self) -> bool {
        let id = self
            .config
            .profile_for(&self.focus.app_id, &self.focus.site)
            .to_string();
        let name = self
            .config
            .profiles
            .get(&id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "All apps".into());
        let next = ActiveProfile { id, name };
        if next == self.active {
            false
        } else {
            self.active = next;
            true
        }
    }

    /// Records what a desktop bridge says is in front. Returns true if it
    /// is different from before.
    pub fn set_focus(&mut self, focus: Focus) -> bool {
        self.remember_app(&focus.app_id);
        if self.focus == focus {
            false
        } else {
            self.focus = focus;
            true
        }
    }

    /// Puts an app at the front of [`State::recent_apps`], once, keeping
    /// the list short.
    fn remember_app(&mut self, app_id: &str) {
        let app_id = app_id.trim();
        if app_id.is_empty() {
            return;
        }
        self.recent_apps.retain(|a| !a.eq_ignore_ascii_case(app_id));
        self.recent_apps.insert(0, app_id.to_string());
        self.recent_apps.truncate(RECENT_APPS);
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
            recent_apps: Vec::new(),
            active: Default::default(),
            conflicts: Vec::new(),
        }
    }

    #[test]
    fn recent_apps_newest_first_once_each() {
        let mut s = state("recent");
        for app in ["code", "firefox", "", "Code", "nautilus"] {
            s.set_focus(Focus {
                source: "gnome-shell".into(),
                app_id: app.into(),
                site: String::new(),
            });
        }
        assert_eq!(s.recent_apps, ["nautilus", "Code", "firefox"]);
        for i in 0..40 {
            s.remember_app(&format!("app{i}"));
        }
        assert_eq!(s.recent_apps.len(), RECENT_APPS);
        assert_eq!(s.recent_apps[0], "app39");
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

    /// A fake focus feed: the bridge reports one window after another and
    /// the profile follows, saying so only when it really changes.
    #[test]
    fn profile_follows_the_focus() {
        let mut s = state("profiles");
        s.set_config_text(
            r#"
[profiles.firefox]
name = "Firefox"
kind = "app"
match = "firefox"

[profiles.github]
name = "GitHub"
kind = "site"
match = "github.com"
parent = "firefox"

[profiles.code]
name = "VS Code"
kind = "app"
match = "code"
"#,
        )
        .unwrap();

        let feed = [
            ("org.gnome.Nautilus", "", None), // already All apps
            ("org.mozilla.firefox", "", Some("firefox")),
            ("org.mozilla.firefox", "news.ycombinator.com", None),
            ("org.mozilla.firefox", "github.com", Some("github")),
            ("org.mozilla.firefox", "gist.github.com", None),
            ("code", "", Some("code")),
            ("Code", "", None),
            ("", "", Some("all")),
        ];
        for (app, site, expect) in feed {
            s.focus = Focus {
                source: "test".into(),
                app_id: app.into(),
                site: site.into(),
            };
            let changed = s.update_active_profile();
            assert_eq!(changed, expect.is_some(), "{app} {site}");
            if let Some(id) = expect {
                assert_eq!(s.active.id, id);
            }
        }
        let _ = std::fs::remove_dir_all(s.path.parent().unwrap());
    }

    #[test]
    fn profile_follows_the_settings() {
        let mut s = state("profile-settings");
        s.focus.app_id = "firefox".into();
        assert!(!s.update_active_profile());
        s.set_config_text(
            "[profiles.ff]\nname = \"Firefox\"\nkind = \"app\"\nmatch = \"firefox\"\n",
        )
        .unwrap();
        assert!(s.update_active_profile());
        assert_eq!(s.active.name, "Firefox");
        s.set_config_text(
            "[profiles.ff]\nname = \"Browser\"\nkind = \"app\"\nmatch = \"firefox\"\n",
        )
        .unwrap();
        assert!(s.update_active_profile());
        assert_eq!(s.active.id, "ff");
        s.set_config_text("").unwrap();
        assert!(s.update_active_profile());
        assert_eq!(s.active, ActiveProfile::default());
        let _ = std::fs::remove_dir_all(s.path.parent().unwrap());
    }
}
