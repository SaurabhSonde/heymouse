//! A stand-in HeyMouse service for screenshots and manual UI checks.
//!
//! It serves the parts of `app.heymouse.Daemon1` the settings app reads, with
//! a made-up MX Master 4, so the app can be looked at on a machine with no
//! mouse attached. It never touches any device.
//!
//!     cargo run --example fake_daemon            # one mouse on Bluetooth
//!     cargo run --example fake_daemon -- empty   # service running, no mouse

use zbus::{connection, interface};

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
            vec![(
                "bt-b042".into(),
                "MX Master 4".into(),
                "Bluetooth".into(),
                85,
            )]
        } else {
            Vec::new()
        }
    }

    fn get_config(&self) -> String {
        String::new()
    }

    fn get_active_profile(&self) -> (String, String) {
        ("default".into(), "Default".into())
    }
}

#[tokio::main]
async fn main() -> zbus::Result<()> {
    let with_mouse = std::env::args().nth(1).as_deref() != Some("empty");
    let _conn = connection::Builder::session()?
        .name("app.heymouse.Daemon1")?
        .serve_at("/app/heymouse/Daemon1", Fake { with_mouse })?
        .build()
        .await?;
    eprintln!("fake HeyMouse service up (mouse: {with_mouse})");
    std::future::pending::<()>().await;
    Ok(())
}
