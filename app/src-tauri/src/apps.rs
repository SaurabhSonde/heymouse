//! The apps you can add a profile for: those that came to the front since
//! the service started, with the names their desktop files give them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use heymouse_config::{Config, ALL_APPS};
use serde::Serialize;

/// An app without a profile yet, for the add list.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecentApp {
    /// The app id or window class, as the profile will match it.
    pub id: String,
    /// For people: the desktop file's name, or a tidy form of the id.
    pub name: String,
    /// The preset the new profile starts with, if HeyMouse has one.
    pub preset: Option<String>,
}

/// HeyMouse's own window comes to the front whenever you use it, so it
/// never needs a profile.
const OWN: &[&str] = &["app.heymouse.heymouse", "heymouse", "heymouse-app"];

/// Folders that hold desktop files, most specific first.
fn application_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".local/share")));
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut dirs: Vec<PathBuf> = data_home.into_iter().collect();
    dirs.extend(
        data_dirs
            .split(':')
            .filter(|d| !d.is_empty())
            .map(PathBuf::from),
    );
    dirs.push("/var/lib/flatpak/exports/share".into());
    if let Some(h) = &home {
        dirs.push(h.join(".local/share/flatpak/exports/share"));
    }
    let mut seen = Vec::new();
    for d in dirs.into_iter().map(|d| d.join("applications")) {
        if !seen.contains(&d) {
            seen.push(d);
        }
    }
    seen
}

/// What a desktop file says about its app: its name and its window class.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub name: Option<String>,
    pub wm_class: Option<String>,
}

/// Reads the plain `Name=` and `StartupWMClass=` of the `[Desktop Entry]`
/// group. Translated names and other groups are skipped.
pub fn parse_entry(text: &str) -> Entry {
    let mut entry = Entry::default();
    let mut in_main = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        if let Some(v) = line.strip_prefix("Name=") {
            entry.name.get_or_insert_with(|| v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("StartupWMClass=") {
            entry.wm_class.get_or_insert_with(|| v.trim().to_string());
        }
    }
    entry
}

/// Desktop files by their id (file name without `.desktop`), lower-cased.
/// A file in an earlier folder wins, as desktops do it.
fn desktop_entries(dirs: &[PathBuf]) -> HashMap<String, Entry> {
    let mut out = HashMap::new();
    for dir in dirs {
        let Ok(read) = std::fs::read_dir(dir) else {
            continue;
        };
        for f in read.flatten() {
            let path = f.path();
            let Some(id) = desktop_id(&path) else {
                continue;
            };
            if out.contains_key(&id) {
                continue;
            }
            // Desktop files are small; a huge one isn't one.
            if f.metadata().map(|m| m.len() > 256 * 1024).unwrap_or(true) {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(&path) {
                out.insert(id, parse_entry(&text));
            }
        }
    }
    out
}

fn desktop_id(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    Some(name.strip_suffix(".desktop")?.to_ascii_lowercase())
}

fn last_part(s: &str) -> &str {
    s.rsplit('.').next().unwrap_or(s)
}

/// The name a person knows an app by.
pub fn name_for(app_id: &str, entries: &HashMap<String, Entry>) -> String {
    let id = app_id.to_ascii_lowercase();
    let id = id.strip_suffix(".desktop").unwrap_or(&id);
    let found = entries
        .get(id)
        .or_else(|| {
            entries.values().find(|e| {
                e.wm_class
                    .as_deref()
                    .is_some_and(|c| c.eq_ignore_ascii_case(id))
            })
        })
        .or_else(|| {
            entries
                .iter()
                .find(|(k, _)| last_part(k) == id)
                .map(|(_, e)| e)
        })
        .and_then(|e| e.name.clone())
        .filter(|n| !n.is_empty());
    found.unwrap_or_else(|| {
        // "org.gnome.Nautilus" reads as "Nautilus", "gnome-terminal-server"
        // as "Gnome terminal server".
        let tail = last_part(app_id.trim_end_matches(".desktop")).replace(['-', '_'], " ");
        let mut c = tail.chars();
        match c.next() {
            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            None => app_id.to_string(),
        }
    })
}

/// The recent apps that no profile covers yet, newest first.
pub fn without_profiles(
    recent: &[String],
    config: &Config,
    entries: &HashMap<String, Entry>,
) -> Vec<RecentApp> {
    recent
        .iter()
        .filter(|id| !id.trim().is_empty())
        .filter(|id| !OWN.contains(&id.to_ascii_lowercase().as_str()))
        .filter(|id| config.profile_for(id, "") == ALL_APPS)
        .map(|id| RecentApp {
            id: id.clone(),
            name: name_for(id, entries),
            preset: crate::presets::for_app(id).map(|p| p.name.to_string()),
        })
        .collect()
}

/// [`without_profiles`] with the desktop files on this computer.
pub fn recent(recent: &[String], config: &Config) -> Vec<RecentApp> {
    without_profiles(recent, config, &desktop_entries(&application_dirs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> HashMap<String, Entry> {
        let mut m = HashMap::new();
        m.insert(
            "org.gnome.nautilus".into(),
            parse_entry("[Desktop Entry]\nName=Files\nName[de]=Dateien\n"),
        );
        m.insert(
            "code".into(),
            parse_entry("[Desktop Entry]\nName=Visual Studio Code\nStartupWMClass=Code\n[Desktop Action new]\nName=New Window\n"),
        );
        m.insert(
            "com.slack.slack".into(),
            parse_entry("[Desktop Entry]\nName=Slack\n"),
        );
        m
    }

    #[test]
    fn desktop_files_are_read_for_their_main_group() {
        let e = parse_entry("# hi\n[Desktop Action x]\nName=Wrong\n[Desktop Entry]\nType=Application\nName = Spaced\nName=Right\nStartupWMClass=right-class\n");
        assert_eq!(e.name.as_deref(), Some("Right"));
        assert_eq!(e.wm_class.as_deref(), Some("right-class"));
    }

    #[test]
    fn names_come_from_desktop_files_or_the_id() {
        let e = entries();
        assert_eq!(name_for("org.gnome.Nautilus", &e), "Files");
        assert_eq!(name_for("Code", &e), "Visual Studio Code");
        assert_eq!(name_for("slack", &e), "Slack");
        assert_eq!(name_for("md.obsidian.Obsidian", &e), "Obsidian");
        assert_eq!(
            name_for("gnome-terminal-server", &e),
            "Gnome terminal server"
        );
    }

    #[test]
    fn apps_with_profiles_and_heymouse_itself_are_left_out() {
        let config = Config::from_toml(
            &(Config::default().to_toml()
                + "[profiles.code]\nname = \"VS Code\"\nkind = \"app\"\nmatch = \"code\"\n"),
        )
        .unwrap();
        let recent: Vec<String> = [
            "app.heymouse.HeyMouse",
            "code",
            "slack",
            "",
            "org.gnome.Nautilus",
        ]
        .map(String::from)
        .into();
        let apps = without_profiles(&recent, &config, &entries());
        let ids: Vec<&str> = apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["slack", "org.gnome.Nautilus"]);
        assert_eq!(apps[0].preset.as_deref(), Some("Slack"));
        assert_eq!(apps[1].preset, None);
    }
}
