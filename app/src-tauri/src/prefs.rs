//! The settings app's own choices, kept apart from the mouse settings the
//! service owns: whether HeyMouse shows in the top bar, and whether it has
//! turned on "start at login" and its GNOME extension the first time.
//!
//! They live in `app.json` in the app's config folder
//! (`~/.config/app.heymouse.HeyMouse/` on Linux).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    /// Show the HeyMouse icon in the top bar. While it shows, closing the
    /// window keeps HeyMouse there instead of quitting.
    pub tray: bool,
    /// HeyMouse turned on "start at login" once, the first time it opened
    /// with the service installed. After that it's the person's choice.
    pub login_set: bool,
    /// HeyMouse turned its GNOME Shell extension on once, the first time it
    /// opened on GNOME with the extension installed. After that it's the
    /// person's choice.
    pub extension_set: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            tray: true,
            login_set: false,
            extension_set: false,
        }
    }
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("app.json"))
}

/// Reads the file; a missing or broken one gives the defaults.
pub fn read_from(path: &Path) -> Prefs {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Writes the file whole, through a temporary file so a crash never leaves
/// half of it.
pub fn write_to(path: &Path, prefs: &Prefs) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(prefs)?)?;
    std::fs::rename(tmp, path)
}

pub fn read(app: &AppHandle) -> Prefs {
    path(app).map(|p| read_from(&p)).unwrap_or_default()
}

pub fn write(app: &AppHandle, prefs: &Prefs) -> Result<(), String> {
    let p = path(app).ok_or("HeyMouse can't find its settings folder.")?;
    write_to(&p, prefs).map_err(|e| format!("Couldn't save the setting: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_broken_file_gives_defaults() {
        let dir = std::env::temp_dir().join(format!("heymouse-prefs-{}", std::process::id()));
        let file = dir.join("app.json");
        assert_eq!(read_from(&file), Prefs::default());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(read_from(&file), Prefs::default());
        // An older file without the field keeps the default.
        std::fs::write(&file, "{}").unwrap();
        assert!(read_from(&file).tray);
        // A file from 0.1.0 has no extension_set: the extension gets turned
        // on once more.
        std::fs::write(&file, r#"{"tray":true,"loginSet":true}"#).unwrap();
        assert!(!read_from(&file).extension_set);
        let off = Prefs {
            tray: false,
            login_set: true,
            extension_set: true,
        };
        write_to(&file, &off).unwrap();
        assert_eq!(read_from(&file), off);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
