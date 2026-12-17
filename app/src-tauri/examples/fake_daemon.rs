//! A stand-in HeyMouse service for screenshots and manual UI checks.
//!
//! It serves the parts of `app.heymouse.Daemon1` the settings app reads, with
//! a made-up MX Master 4, so the app can be looked at on a machine with no
//! mouse attached. It never touches any device.
//!
//!     cargo run --example fake_daemon            # one mouse on Bluetooth
//!     cargo run --example fake_daemon -- empty   # service running, no mouse
//!     cargo run --example fake_daemon -- press   # and press the haptic panel
//!                                                # every few seconds
//!
//! Changes the app makes with `SetConfig` are checked the way the real
//! service checks them and kept until it stops; nothing is written to disk.
//! `HEYMOUSE_FAKE_PROFILE=code` makes VS Code the profile in use.

use std::sync::Mutex;
use std::time::Duration;

use heymouse_config::Config;

use zbus::object_server::SignalEmitter;
use zbus::{connection, fdo, interface};

/// Three app profiles on top of the defaults, so the Overview has
/// something to count.
const APP_PROFILES: &str = r#"
[profiles.code]
name = "VS Code"
kind = "app"
match = "code"
buttons = { back = "key:Ctrl+Z" }

[profiles.files]
name = "Files"
kind = "app"
match = "nautilus"

[profiles.firefox]
name = "Firefox"
kind = "app"
match = "firefox"
"#;

struct Fake {
    with_mouse: bool,
    config: Mutex<Config>,
}

#[interface(name = "app.heymouse.Daemon1")]
impl Fake {
    #[zbus(property)]
    fn version(&self) -> String {
        "0.1.0".into()
    }

    #[zbus(property)]
    fn conflicts(&self) -> Vec<String> {
        // HEYMOUSE_FAKE_CONFLICTS=Solaar,logiops shows the warning.
        std::env::var("HEYMOUSE_FAKE_CONFLICTS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect()
    }

    fn list_devices(&self) -> Vec<(String, String, String, i32)> {
        if self.with_mouse {
            // HEYMOUSE_FAKE_NAME tries another model's drawing.
            let (id, name) = match std::env::var("HEYMOUSE_FAKE_NAME") {
                Ok(name) => ("bt-0000".into(), name),
                Err(_) => ("bt-b042".into(), "MX Master 4".into()),
            };
            vec![(id, name, "Bluetooth".into(), 85)]
        } else {
            Vec::new()
        }
    }

    fn get_config(&self) -> String {
        self.config.lock().unwrap().to_toml()
    }

    async fn set_config(
        &self,
        text: String,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let config =
            Config::from_toml(&text).map_err(|e| fdo::Error::InvalidArgs(e.to_string()))?;
        *self.config.lock().unwrap() = config;
        eprintln!("settings changed:\n{text}");
        let _ = Fake::config_changed(&emitter).await;
        Ok(())
    }

    fn play_haptic(&self, pattern: String) -> fdo::Result<()> {
        const KNOWN: [&str; 6] = [
            "tick",
            "double-tick",
            "bump",
            "buzz",
            "ramp-up",
            "heartbeat",
        ];
        if !KNOWN.contains(&pattern.as_str()) {
            return Err(fdo::Error::InvalidArgs(format!(
                "no tap pattern called {pattern}"
            )));
        }
        eprintln!("haptic: {pattern}");
        Ok(())
    }

    /// A few apps, as if you had just used them. HEYMOUSE_FAKE_RECENT
    /// replaces them (comma-separated, empty for none).
    fn recent_apps(&self) -> Vec<String> {
        let list = std::env::var("HEYMOUSE_FAKE_RECENT").unwrap_or_else(|_| {
            "app.heymouse.HeyMouse,org.gnome.Ptyxis,code,firefox,slack,org.gnome.Nautilus,md.obsidian.Obsidian".into()
        });
        list.split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect()
    }

    /// Who reports the app in front. HEYMOUSE_FAKE_FOCUS_SOURCE changes it
    /// ("gnome-shell" by default, "x11", or empty for nobody).
    fn get_focus(&self) -> (String, String, String) {
        let source =
            std::env::var("HEYMOUSE_FAKE_FOCUS_SOURCE").unwrap_or_else(|_| "gnome-shell".into());
        (source, "code".into(), String::new())
    }

    fn get_active_profile(&self) -> (String, String) {
        let id = std::env::var("HEYMOUSE_FAKE_PROFILE").unwrap_or_else(|_| "all".into());
        let config = self.config.lock().unwrap();
        match config.profiles.get(&id) {
            Some(p) => (id, p.name.clone()),
            None => ("all".into(), "All apps".into()),
        }
    }

    #[zbus(signal)]
    async fn config_changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn button_pressed(
        emitter: &SignalEmitter<'_>,
        device: &str,
        control: u16,
        pressed: bool,
    ) -> zbus::Result<()>;
}

#[tokio::main]
async fn main() -> zbus::Result<()> {
    let arg = std::env::args().nth(1);
    let with_mouse = arg.as_deref() != Some("empty");
    let conn = connection::Builder::session()?
        .name("app.heymouse.Daemon1")?
        .serve_at(
            "/app/heymouse/Daemon1",
            Fake {
                with_mouse,
                config: Mutex::new(
                    Config::from_toml(&(Config::default().to_toml() + APP_PROFILES))
                        .expect("the fake settings read"),
                ),
            },
        )?
        .build()
        .await?;
    eprintln!("fake HeyMouse service up (mouse: {with_mouse})");
    if arg.as_deref() == Some("press") {
        let emitter = SignalEmitter::new(&conn, "/app/heymouse/Daemon1")?;
        // FAKE_PRESS picks the control, in hex (0x0050 is a left click,
        // 0xF001 the wheel turning); the haptic panel by default.
        let control = std::env::var("FAKE_PRESS")
            .ok()
            .and_then(|v| u16::from_str_radix(v.trim_start_matches("0x"), 16).ok())
            .unwrap_or(0x01A0);
        loop {
            tokio::time::sleep(Duration::from_millis(1000)).await;
            Fake::button_pressed(&emitter, "bt-b042", control, true).await?;
            tokio::time::sleep(Duration::from_millis(4000)).await;
            Fake::button_pressed(&emitter, "bt-b042", control, false).await?;
        }
    }
    std::future::pending::<()>().await;
    Ok(())
}
