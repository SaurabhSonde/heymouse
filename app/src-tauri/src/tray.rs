//! The HeyMouse icon in the top bar: the mouse's battery, the profile in
//! use, and a way back to the window.
//!
//! On GNOME the icon shows through the AppIndicator extension, which Ubuntu
//! turns on by default. It needs the Ayatana AppIndicator library; without
//! it HeyMouse simply runs without an icon.

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};
use zbus::Connection;

use crate::service::Snapshot;

const ID: &str = "main";
/// Rendered by app/scripts/render-icons.sh from icons/heymouse-small.svg.
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray.png");

/// The two lines that change, kept to update them in place.
struct Lines {
    mouse: MenuItem<Wry>,
    profile: MenuItem<Wry>,
}

/// The menu's first line: the mouse and its battery.
pub fn mouse_text(s: &Snapshot) -> String {
    if !s.running {
        return "HeyMouse isn't running".into();
    }
    match s.devices.first() {
        None => "Looking for your mouse".into(),
        Some(d) => match d.battery {
            Some(b) => format!("{} · {b}%", d.name),
            None => d.name.clone(),
        },
    }
}

/// The menu's second line: the profile in use.
pub fn profile_text(s: &Snapshot) -> String {
    if s.running && !s.active_profile.is_empty() {
        format!("Profile: {}", s.active_profile)
    } else {
        "Profile: none".into()
    }
}

/// Whether the library the icon needs is on this computer. Without this
/// check the tray code would stop the app when it can't load it.
fn indicator_library_present() -> bool {
    const NAMES: [&str; 2] = ["libayatana-appindicator3.so.1", "libappindicator3.so.1"];
    const DIRS: [&str; 6] = [
        "/usr/lib/x86_64-linux-gnu",
        "/usr/lib/aarch64-linux-gnu",
        "/usr/lib64",
        "/usr/lib",
        "/lib/x86_64-linux-gnu",
        "/lib/aarch64-linux-gnu",
    ];
    DIRS.iter().any(|d| {
        NAMES
            .iter()
            .any(|n| std::path::Path::new(d).join(n).exists())
    })
}

/// Brings the window back, from the menu or a second launch.
pub fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Makes the icon, shown or hidden as the person chose. Does nothing when
/// the indicator library is missing.
pub fn create(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    if !indicator_library_present() {
        eprintln!("heymouse-app: no AppIndicator library, so no top bar icon");
        return Ok(());
    }
    let snap = Snapshot::default();
    let mouse = MenuItem::with_id(app, "mouse", mouse_text(&snap), false, None::<&str>)?;
    let profile = MenuItem::with_id(app, "profile", profile_text(&snap), false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open HeyMouse", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let gap = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&mouse, &profile, &gap, &open, &quit])?;
    let mut builder = TrayIconBuilder::with_id(ID)
        .tooltip("HeyMouse")
        .menu(&menu)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show_window(app),
            "quit" => app.exit(0),
            _ => {}
        });
    // The small drawing, with one bold motion line, stays sharp at top bar
    // size; the full icon's two thin lines blur together there.
    match Image::from_bytes(TRAY_ICON) {
        Ok(icon) => builder = builder.icon(icon),
        Err(e) => {
            eprintln!("heymouse-app: top bar icon unreadable, using the app icon: {e}");
            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
        }
    }
    let tray = builder.build(app)?;
    tray.set_visible(visible)?;
    app.manage(Lines { mouse, profile });
    Ok(())
}

/// Shows or hides the icon. False when there is no icon to show.
pub fn set_visible(app: &AppHandle, visible: bool) -> bool {
    app.tray_by_id(ID)
        .is_some_and(|t| t.set_visible(visible).is_ok())
}

/// The icon is in the top bar now, so closing the window keeps HeyMouse
/// running there.
pub fn is_shown(app: &AppHandle) -> bool {
    app.try_state::<Lines>().is_some() && crate::prefs::read(app).tray
}

/// Rereads the service and updates the menu's lines.
pub async fn refresh(app: &AppHandle, bus: &Connection) {
    let Some(lines) = app.try_state::<Lines>() else {
        return;
    };
    let snap = crate::service::snapshot(bus).await.unwrap_or_default();
    let _ = lines.mouse.set_text(mouse_text(&snap));
    let _ = lines.profile.set_text(profile_text(&snap));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::Device;

    #[test]
    fn menu_lines() {
        let off = Snapshot::default();
        assert_eq!(mouse_text(&off), "HeyMouse isn't running");
        assert_eq!(profile_text(&off), "Profile: none");
        let mut on = Snapshot {
            running: true,
            active_profile: "VS Code".into(),
            ..Snapshot::default()
        };
        assert_eq!(mouse_text(&on), "Looking for your mouse");
        on.devices.push(Device {
            id: "a".into(),
            name: "MX Master 4".into(),
            connection: "Bluetooth".into(),
            battery: Some(85),
        });
        assert_eq!(mouse_text(&on), "MX Master 4 · 85%");
        assert_eq!(profile_text(&on), "Profile: VS Code");
        on.devices[0].battery = None;
        assert_eq!(mouse_text(&on), "MX Master 4");
    }
}
