//! HeyMouse background service.
//!
//! Runs as the logged-in user (never as root), owns the connection to the
//! mouse and applies the user's settings. The settings app and the desktop
//! bridges only talk to it over D-Bus.

fn main() {
    println!(
        "heymoused {} (not functional yet)",
        env!("CARGO_PKG_VERSION")
    );
}
