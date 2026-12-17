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

use std::time::Duration;

use zbus::object_server::SignalEmitter;
use zbus::{connection, interface};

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
}

#[interface(name = "app.heymouse.Daemon1")]
impl Fake {
    #[zbus(property)]
    fn version(&self) -> String {
        "0.1.0".into()
    }

    #[zbus(property)]
    fn conflicts(&self) -> Vec<String> {
        Vec::new()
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
        heymouse_config::Config::default().to_toml() + APP_PROFILES
    }

    fn get_active_profile(&self) -> (String, String) {
        ("all".into(), "All apps".into())
    }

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
        .serve_at("/app/heymouse/Daemon1", Fake { with_mouse })?
        .build()
        .await?;
    eprintln!("fake HeyMouse service up (mouse: {with_mouse})");
    if arg.as_deref() == Some("press") {
        let emitter = SignalEmitter::new(&conn, "/app/heymouse/Daemon1")?;
        loop {
            tokio::time::sleep(Duration::from_millis(1000)).await;
            Fake::button_pressed(&emitter, "bt-b042", 0x01A0, true).await?;
            tokio::time::sleep(Duration::from_millis(4000)).await;
            Fake::button_pressed(&emitter, "bt-b042", 0x01A0, false).await?;
        }
    }
    std::future::pending::<()>().await;
    Ok(())
}
