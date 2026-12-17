//! What the Settings screen shows about this computer: whether the service
//! starts at login, which helper tells it the app in front, and a report
//! for bug reports.
//!
//! Nothing here touches the mouse. Turning "start at login" on or off runs
//! `systemctl --user enable|disable heymoused.service`, nothing else.

use std::path::Path;
use std::process::Command;

use serde::Serialize;

pub const UNIT: &str = "heymoused.service";
pub const SOURCE_URL: &str = "https://github.com/SaurabhSonde/heymouse";
pub const RELEASES_URL: &str = "https://github.com/SaurabhSonde/heymouse/releases";
const EXTENSION_UUID: &str = "heymouse@heymouse.app";

/// Whether the service starts when you log in.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LoginStart {
    /// The service is installed as a systemd user unit, so it can be turned
    /// on or off. Not when HeyMouse runs from its source folder.
    pub available: bool,
    pub enabled: bool,
}

/// Reads `systemctl is-enabled` output. Only an installed unit can be
/// switched; "not-found" and errors read as not available.
pub fn parse_is_enabled(out: &str) -> LoginStart {
    match out.trim() {
        "enabled" | "enabled-runtime" | "linked" | "linked-runtime" | "alias" => LoginStart {
            available: true,
            enabled: true,
        },
        "disabled" | "indirect" | "static" => LoginStart {
            available: true,
            enabled: false,
        },
        _ => LoginStart {
            available: false,
            enabled: false,
        },
    }
}

pub fn login_start() -> LoginStart {
    Command::new("systemctl")
        .args(["--user", "is-enabled", UNIT])
        .output()
        .map(|o| parse_is_enabled(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or(LoginStart {
            available: false,
            enabled: false,
        })
}

pub fn set_login_start(on: bool) -> Result<LoginStart, String> {
    let verb = if on { "enable" } else { "disable" };
    let out = Command::new("systemctl")
        .args(["--user", verb, UNIT])
        .output()
        .map_err(|_| "systemctl isn't available here.".to_string())?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        let why = why.lines().next().unwrap_or("").trim();
        return Err(if why.is_empty() {
            format!("systemctl couldn't {verb} the service.")
        } else {
            format!("systemctl couldn't {verb} the service: {why:.120}")
        });
    }
    Ok(login_start())
}

/// The desktop HeyMouse runs on, and whether its GNOME helper is there.
#[derive(Debug, Clone, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Desktop {
    /// The system's name, like "Ubuntu 24.04.1 LTS", or empty.
    pub os: String,
    /// "wayland", "x11" or empty.
    pub session: String,
    /// GNOME's version, like "46.0", or empty off GNOME.
    pub gnome: String,
    /// The HeyMouse GNOME Shell extension is installed for this user or
    /// for everyone.
    pub extension_installed: bool,
    /// GNOME's settings list the extension as turned on. It runs once GNOME
    /// Shell has loaded it, which on Wayland can take one log out.
    pub extension_enabled: bool,
    /// Who tells the service the app in front: "gnome-shell", "x11" or
    /// empty.
    pub focus_source: String,
}

/// "GNOME Shell 46.0" → "46.0".
pub fn parse_gnome_version(out: &str) -> String {
    out.trim()
        .rsplit(' ')
        .next()
        .filter(|v| v.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .unwrap_or("")
        .to_string()
}

pub fn is_gnome() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .map(|d| d.split(':').any(|p| p.eq_ignore_ascii_case("gnome")))
        .unwrap_or(false)
}

pub fn extension_installed() -> bool {
    let mut dirs = vec![std::path::PathBuf::from(
        "/usr/share/gnome-shell/extensions",
    )];
    if let Some(home) = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share")))
    {
        dirs.insert(0, home.join("gnome-shell/extensions"));
    }
    dirs.iter()
        .any(|d| d.join(EXTENSION_UUID).join("metadata.json").is_file())
}

pub fn desktop(focus_source: String) -> Desktop {
    let gnome = if is_gnome() {
        Command::new("gnome-shell")
            .arg("--version")
            .output()
            .map(|o| parse_gnome_version(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or_default()
    } else {
        String::new()
    };
    Desktop {
        os: os_name(),
        session: std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
        gnome,
        extension_installed: extension_installed(),
        extension_enabled: is_gnome() && extension_enabled(),
        focus_source,
    }
}

/// Reads a list as `gsettings get` prints it: `['a', 'b']`, or `@as []`
/// when empty.
pub fn parse_strv(out: &str) -> Vec<String> {
    let t = out.trim();
    let t = t.strip_prefix("@as").unwrap_or(t).trim();
    let Some(inner) = t.strip_prefix('[').and_then(|t| t.strip_suffix(']')) else {
        return Vec::new();
    };
    inner
        .split(',')
        .map(|i| i.trim().trim_matches(|c| c == '\'' || c == '"').to_string())
        .filter(|i| !i.is_empty())
        .collect()
}

/// Writes a list the way `gsettings set` reads it.
pub fn format_strv(list: &[String]) -> String {
    let items: Vec<String> = list
        .iter()
        .map(|i| format!("'{}'", i.replace('\\', "\\\\").replace('\'', "\\'")))
        .collect();
    format!("[{}]", items.join(", "))
}

/// The two lists after turning the extension on: added to the turned-on
/// list once, and taken out of the turned-off one. `None` when both are
/// already right.
pub fn turn_on(
    uuid: &str,
    enabled: &[String],
    disabled: &[String],
) -> Option<(Vec<String>, Vec<String>)> {
    let on = enabled.iter().any(|u| u == uuid);
    let off = disabled.iter().any(|u| u == uuid);
    if on && !off {
        return None;
    }
    let mut enabled = enabled.to_vec();
    if !on {
        enabled.push(uuid.to_string());
    }
    let disabled = disabled.iter().filter(|u| *u != uuid).cloned().collect();
    Some((enabled, disabled))
}

const SHELL_SCHEMA: &str = "org.gnome.shell";

fn shell_list(key: &str) -> Result<Vec<String>, String> {
    let out = Command::new("gsettings")
        .args(["get", SHELL_SCHEMA, key])
        .output()
        .map_err(|_| "gsettings isn't available here.".to_string())?;
    if !out.status.success() {
        return Err("GNOME's settings couldn't be read.".into());
    }
    Ok(parse_strv(&String::from_utf8_lossy(&out.stdout)))
}

fn set_shell_list(key: &str, list: &[String]) -> Result<(), String> {
    let out = Command::new("gsettings")
        .args(["set", SHELL_SCHEMA, key, &format_strv(list)])
        .output()
        .map_err(|_| "gsettings isn't available here.".to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err("GNOME's settings couldn't be changed.".into())
    }
}

/// GNOME's settings list the HeyMouse extension as on.
pub fn extension_enabled() -> bool {
    let on = shell_list("enabled-extensions").unwrap_or_default();
    let off = shell_list("disabled-extensions").unwrap_or_default();
    on.iter().any(|u| u == EXTENSION_UUID) && !off.iter().any(|u| u == EXTENSION_UUID)
}

/// Turns the HeyMouse extension on in GNOME's settings. This works even
/// before GNOME Shell has seen the extension: a running shell loads it
/// straight away when it knows it, and otherwise at the next login.
/// Nothing else in GNOME's settings changes.
pub fn enable_extension() -> Result<(), String> {
    if !is_gnome() {
        return Err("The extension is only for GNOME.".into());
    }
    if !extension_installed() {
        return Err("The HeyMouse extension isn't installed.".into());
    }
    let enabled = shell_list("enabled-extensions")?;
    let disabled = shell_list("disabled-extensions")?;
    if let Some((enabled, disabled)) = turn_on(EXTENSION_UUID, &enabled, &disabled) {
        set_shell_list("enabled-extensions", &enabled)?;
        set_shell_list("disabled-extensions", &disabled)?;
    }
    Ok(())
}

/// `PRETTY_NAME` from os-release text.
pub fn parse_os_name(text: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .map(|v| v.trim().trim_matches('"').to_string())
        .unwrap_or_default()
}

/// Everything in the device report, gathered by the caller.
pub struct ReportInput<'a> {
    pub app_version: &'a str,
    pub snapshot: &'a crate::service::Snapshot,
    pub checks: &'a crate::checks::Checks,
    pub desktop: &'a Desktop,
    pub os: String,
    pub kernel: String,
}

/// Plain text to paste into a bug report. It holds versions and what
/// HeyMouse sees of the mouse, and nothing about the person: no user name,
/// computer name or settings file.
pub fn report(r: &ReportInput) -> String {
    let or = |s: &str, none: &str| {
        if s.is_empty() {
            none.to_string()
        } else {
            s.to_string()
        }
    };
    let mut out = String::new();
    let mut line = |k: &str, v: String| out.push_str(&format!("{k:<14}{v}\n"));
    line("HeyMouse app", r.app_version.to_string());
    line(
        "Service",
        if r.snapshot.running {
            or(&r.snapshot.version, "running")
        } else {
            "not running".into()
        },
    );
    line("System", or(&r.os, "unknown"));
    line("Kernel", or(&r.kernel, "unknown"));
    line(
        "Desktop",
        match (r.desktop.gnome.as_str(), r.desktop.session.as_str()) {
            ("", "") => "unknown".into(),
            ("", s) => s.to_string(),
            (g, "") => format!("GNOME {g}"),
            (g, s) => format!("GNOME {g}, {s}"),
        },
    );
    line(
        "App in front",
        match r.desktop.focus_source.as_str() {
            "gnome-shell" => "from the GNOME Shell extension".into(),
            "x11" => "read from X11".into(),
            _ => "nobody has reported it".into(),
        },
    );
    line("Profile", or(&r.snapshot.active_profile, "none"));
    if r.snapshot.devices.is_empty() {
        line("Mice", "none".into());
    }
    for d in &r.snapshot.devices {
        let battery = d
            .battery
            .map_or("battery unknown".into(), |b| format!("{b}%"));
        line("Mouse", format!("{} ({}, {battery})", d.name, d.connection));
    }
    line(
        "Receivers",
        if r.checks.receivers.is_empty() {
            "none".into()
        } else {
            r.checks.receivers.join(", ")
        },
    );
    line(
        "Permission",
        match r.checks.permission {
            Some(true) => "can open every device".into(),
            Some(false) => "missing for some devices".into(),
            None => "nothing to check".into(),
        },
    );
    line(
        "Also running",
        if r.snapshot.conflicts.is_empty() {
            "nothing".into()
        } else {
            r.snapshot.conflicts.join(", ")
        },
    );
    out
}

pub fn os_name() -> String {
    std::fs::read_to_string("/etc/os-release")
        .map(|t| parse_os_name(&t))
        .unwrap_or_default()
}

pub fn kernel() -> String {
    std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|t| t.trim().to_string())
        .unwrap_or_default()
}

/// Opens one of HeyMouse's own pages in the browser: "source" or
/// "releases". Nothing else can be opened from here.
pub fn open_page(which: &str) -> Result<(), String> {
    let url = match which {
        "source" => SOURCE_URL,
        "releases" => RELEASES_URL,
        _ => return Err("HeyMouse doesn't have that page.".into()),
    };
    Command::new("xdg-open")
        .arg(url)
        .spawn()
        .map(drop)
        .map_err(|_| format!("Open {url} in your browser."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::{Device, Snapshot};

    #[test]
    fn systemctl_answers() {
        assert_eq!(
            parse_is_enabled("enabled\n"),
            LoginStart {
                available: true,
                enabled: true
            }
        );
        assert_eq!(
            parse_is_enabled("disabled\n"),
            LoginStart {
                available: true,
                enabled: false
            }
        );
        assert!(!parse_is_enabled("not-found\n").available);
        assert!(!parse_is_enabled("").available);
    }

    #[test]
    fn gsettings_lists() {
        assert_eq!(parse_strv("@as []\n"), Vec::<String>::new());
        assert_eq!(parse_strv("[]"), Vec::<String>::new());
        assert_eq!(
            parse_strv("['ding@rastersoft.com', 'ubuntu-dock@ubuntu.com']\n"),
            vec!["ding@rastersoft.com", "ubuntu-dock@ubuntu.com"]
        );
        assert_eq!(parse_strv("garbage"), Vec::<String>::new());
        let list = vec!["a@b".to_string(), "c@d".to_string()];
        assert_eq!(format_strv(&list), "['a@b', 'c@d']");
        assert_eq!(parse_strv(&format_strv(&list)), list);
        assert_eq!(format_strv(&[]), "[]");
    }

    #[test]
    fn turning_the_extension_on() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let u = "heymouse@heymouse.app";
        // Off: added at the end, others kept in order.
        assert_eq!(
            turn_on(u, &s(&["ding@rastersoft.com"]), &s(&[])),
            Some((s(&["ding@rastersoft.com", u]), s(&[])))
        );
        // Turned off by hand: taken out of the turned-off list too.
        assert_eq!(
            turn_on(u, &s(&[u]), &s(&[u, "x@y"])),
            Some((s(&[u]), s(&["x@y"])))
        );
        // Already on: nothing to change.
        assert_eq!(turn_on(u, &s(&["a", u]), &s(&["x@y"])), None);
    }

    #[test]
    fn gnome_and_os_versions() {
        assert_eq!(parse_gnome_version("GNOME Shell 46.0\n"), "46.0");
        assert_eq!(parse_gnome_version("GNOME Shell 50.beta"), "50.beta");
        assert_eq!(parse_gnome_version(""), "");
        assert_eq!(
            parse_os_name("NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\n"),
            "Ubuntu 24.04.1 LTS"
        );
        assert_eq!(parse_os_name("NAME=x"), "");
    }

    #[test]
    fn report_lists_what_heymouse_sees() {
        let snapshot = Snapshot {
            running: true,
            version: "0.1.0".into(),
            devices: vec![Device {
                id: "x".into(),
                name: "MX Master 4".into(),
                connection: "Bluetooth".into(),
                battery: Some(85),
            }],
            conflicts: vec!["Solaar".into()],
            active_profile: "All apps".into(),
        };
        let checks = crate::checks::Checks {
            receivers: vec![],
            found: 1,
            permission: Some(true),
        };
        let desktop = Desktop {
            os: String::new(),
            session: "wayland".into(),
            gnome: "50.1".into(),
            extension_installed: true,
            extension_enabled: true,
            focus_source: "gnome-shell".into(),
        };
        let text = report(&ReportInput {
            app_version: "0.1.0",
            snapshot: &snapshot,
            checks: &checks,
            desktop: &desktop,
            os: "Ubuntu 25.10".into(),
            kernel: "6.17.0".into(),
        });
        assert!(text.contains("MX Master 4 (Bluetooth, 85%)"));
        assert!(text.contains("GNOME 50.1, wayland"));
        assert!(text.contains("from the GNOME Shell extension"));
        assert!(text.contains("Also running  Solaar"));
        assert!(text.contains("Receivers     none"));
    }
}
