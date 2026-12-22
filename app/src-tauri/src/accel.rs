//! Pointer acceleration, which belongs to the desktop, not to the mouse.
//!
//! The desktop keeps this setting itself and applies it to every mouse, so
//! the app reads and changes it right there, the same switch as in the
//! desktop's own mouse settings. HeyMouse never sets it unless you flip it
//! here, so installing HeyMouse doesn't change how the pointer feels.
//!
//! GNOME (with Ubuntu's and Budgie's sessions), Cinnamon and MATE keep it
//! in `gsettings` as an `accel-profile`: `flat` is off, `adaptive` is on, and
//! `default` means the desktop's default, which for a mouse is on. Other
//! desktops keep it their own way; there the switch says to use the
//! desktop's settings instead.

use std::process::Command;

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Acceleration {
    /// This desktop's setting can be read and changed from the app.
    pub available: bool,
    pub on: bool,
}

const UNAVAILABLE: Acceleration = Acceleration {
    available: false,
    on: false,
};

/// The `gsettings` schema that holds the mouse's acceleration profile on
/// the desktop named by `XDG_CURRENT_DESKTOP` (a colon-separated list).
pub fn schema_for(desktop: &str) -> Option<&'static str> {
    let names: Vec<String> = desktop
        .split(':')
        .map(|s| s.trim().to_lowercase())
        .collect();
    let has = |n: &str| names.iter().any(|x| x == n);
    if has("x-cinnamon") || has("cinnamon") {
        Some("org.cinnamon.desktop.peripherals.mouse")
    } else if has("mate") {
        Some("org.mate.peripherals-mouse")
    } else if has("gnome") || has("ubuntu") || has("budgie") || has("pantheon") || has("unity") {
        Some("org.gnome.desktop.peripherals.mouse")
    } else {
        None
    }
}

/// Reads `gsettings get` output for `accel-profile`.
pub fn parse_profile(out: &str) -> Option<bool> {
    match out.trim().trim_matches('\'') {
        "flat" => Some(false),
        "adaptive" | "default" => Some(true),
        _ => None,
    }
}

fn schema() -> Option<&'static str> {
    schema_for(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
}

fn read(schema: &str) -> Option<bool> {
    let out = Command::new("gsettings")
        .args(["get", schema, "accel-profile"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_profile(&String::from_utf8_lossy(&out.stdout))
}

pub fn get() -> Acceleration {
    match schema().and_then(read) {
        Some(on) => Acceleration {
            available: true,
            on,
        },
        None => UNAVAILABLE,
    }
}

pub fn set(on: bool) -> Result<Acceleration, String> {
    let schema = schema().ok_or("Set this in your desktop's mouse settings.")?;
    let value = if on { "adaptive" } else { "flat" };
    let out = Command::new("gsettings")
        .args(["set", schema, "accel-profile", value])
        .output()
        .map_err(|_| "gsettings isn't available here.".to_string())?;
    if !out.status.success() {
        return Err("Your desktop's mouse settings couldn't be changed.".into());
    }
    let now = get();
    if now.available && now.on == on {
        Ok(now)
    } else {
        Err("Your desktop didn't take the change.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_desktops_schema() {
        assert_eq!(
            schema_for("ubuntu:GNOME"),
            Some("org.gnome.desktop.peripherals.mouse")
        );
        assert_eq!(
            schema_for("GNOME"),
            Some("org.gnome.desktop.peripherals.mouse")
        );
        assert_eq!(
            schema_for("X-Cinnamon"),
            Some("org.cinnamon.desktop.peripherals.mouse")
        );
        assert_eq!(schema_for("MATE"), Some("org.mate.peripherals-mouse"));
        assert_eq!(
            schema_for("Budgie:GNOME"),
            Some("org.gnome.desktop.peripherals.mouse")
        );
        assert_eq!(schema_for("KDE"), None);
        assert_eq!(schema_for("XFCE"), None);
        assert_eq!(schema_for(""), None);
    }

    #[test]
    fn reads_the_profile() {
        assert_eq!(parse_profile("'flat'\n"), Some(false));
        assert_eq!(parse_profile("'adaptive'\n"), Some(true));
        assert_eq!(parse_profile("'default'\n"), Some(true));
        assert_eq!(parse_profile("'custom'\n"), None);
        assert_eq!(parse_profile(""), None);
    }
}
