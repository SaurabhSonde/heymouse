//! The apps you can add a profile for: every app on this computer with a
//! launcher (an XDG desktop entry), marked with the ones that came to the
//! front lately and the ones that already have a profile.
//!
//! **Which id a profile gets.** Profiles match the id the focus bridge
//! reports for the window in front (see `heymouse-config`'s matching
//! rules). On GNOME the Shell extension reports the app's desktop file id,
//! like `org.gnome.Ptyxis.desktop`, so a profile made from a launcher
//! matches its desktop file id. The X11 bridge, used off GNOME, reports
//! the window's `WM_CLASS`, which is what a launcher's `StartupWMClass`
//! names, so there the profile matches that when the launcher has one.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use heymouse_config::{Config, ALL_APPS};
use serde::Serialize;

/// An app with a launcher, for the add list.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct App {
    /// What a new profile for it matches: the id the focus bridge reports
    /// for its windows.
    pub id: String,
    /// The desktop file id, like `org.gnome.Ptyxis.desktop`.
    pub desktop_id: String,
    /// For people, in the user's language when the launcher has it.
    pub name: String,
    /// The launcher's `Icon`, to ask [`crate::icons::data_url`] for.
    pub icon: Option<String>,
    /// The preset a new profile starts with, if HeyMouse has one.
    pub preset: Option<String>,
    /// The profile that already covers it, if any.
    pub profile: Option<String>,
    /// Its place among the apps that came to the front lately, newest
    /// first, if it's one of them.
    pub recent: Option<usize>,
}

/// HeyMouse's own window comes to the front whenever you use it, so it
/// never needs a profile.
const OWN: &[&str] = &["app.heymouse.heymouse", "heymouse", "heymouse-app"];

/// Who tells the service which app is in front, which decides the id a
/// new profile matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bridge {
    /// The GNOME Shell extension: desktop file ids.
    Shell,
    /// The X11 bridge: window classes.
    X11,
}

impl Bridge {
    /// From the service's focus source ("gnome-shell", "x11", or empty
    /// when nobody has reported yet), else from the session.
    pub fn guess(source: &str, current_desktop: &str, session_type: &str, display: bool) -> Self {
        let gnome = current_desktop
            .split(':')
            .any(|d| d.eq_ignore_ascii_case("gnome"));
        match source {
            "gnome-shell" => Bridge::Shell,
            "x11" => Bridge::X11,
            _ if gnome => Bridge::Shell,
            _ if display && !session_type.eq_ignore_ascii_case("wayland") => Bridge::X11,
            _ => Bridge::Shell,
        }
    }
}

/// Folders that hold desktop files, most important first: the user's own,
/// then each of `XDG_DATA_DIRS`, then Flatpak's and Snap's in case they're
/// missing from it.
fn application_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .filter(|s| !s.is_empty())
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
    if let Some(h) = &home {
        dirs.push(h.join(".local/share/flatpak/exports/share"));
    }
    dirs.push("/var/lib/flatpak/exports/share".into());
    dirs.push("/var/lib/snapd/desktop".into());
    let mut seen = Vec::new();
    for d in dirs.into_iter().map(|d| d.join("applications")) {
        if !seen.contains(&d) {
            seen.push(d);
        }
    }
    seen
}

/// What a desktop file's `[Desktop Entry]` group says.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: Option<String>,
    pub name: Option<String>,
    /// `Name[xx]` values, by their locale.
    pub names: Vec<(String, String)>,
    pub wm_class: Option<String>,
    pub icon: Option<String>,
    pub try_exec: Option<String>,
    pub no_display: bool,
    pub hidden: bool,
    pub terminal: bool,
    pub only_show_in: Vec<String>,
    pub not_show_in: Vec<String>,
}

/// A value with the spec's escapes (`\s`, `\n`, `\t`, `\r`, `\\`) undone.
fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}

fn list(v: &str) -> Vec<String> {
    v.split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// Reads the `[Desktop Entry]` group. Other groups, like actions, are
/// skipped; the first of a repeated key counts.
pub fn parse_entry(text: &str) -> Entry {
    let mut e = Entry::default();
    let mut in_main = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), unescape(value.trim()));
        let yes = value.eq_ignore_ascii_case("true");
        let slot = match key {
            "Type" => &mut e.kind,
            "Name" => &mut e.name,
            "StartupWMClass" => &mut e.wm_class,
            "Icon" => &mut e.icon,
            "TryExec" => &mut e.try_exec,
            "NoDisplay" => {
                e.no_display = yes;
                continue;
            }
            "Hidden" => {
                e.hidden = yes;
                continue;
            }
            "Terminal" => {
                e.terminal = yes;
                continue;
            }
            "OnlyShowIn" => {
                e.only_show_in = list(&value);
                continue;
            }
            "NotShowIn" => {
                e.not_show_in = list(&value);
                continue;
            }
            _ => {
                let locale = key.strip_prefix("Name[").and_then(|k| k.strip_suffix(']'));
                if let Some(locale) = locale {
                    if !e.names.iter().any(|(l, _)| l == locale) {
                        e.names.push((locale.to_string(), value));
                    }
                }
                continue;
            }
        };
        slot.get_or_insert(value);
    }
    e
}

/// The `Name[...]` keys to try for a locale like `pt_BR.UTF-8@euro`, best
/// first, as the desktop entry spec orders them.
pub fn locale_keys(locale: &str) -> Vec<String> {
    let (rest, modifier) = match locale.trim().split_once('@') {
        Some((r, m)) => (r, Some(m)),
        None => (locale.trim(), None),
    };
    let rest = rest.split('.').next().unwrap_or(rest);
    if rest.is_empty() || rest == "C" || rest == "POSIX" {
        return Vec::new();
    }
    let (lang, country) = match rest.split_once('_') {
        Some((l, c)) => (l, Some(c)),
        None => (rest, None),
    };
    let mut keys = Vec::new();
    if let (Some(c), Some(m)) = (country, modifier) {
        keys.push(format!("{lang}_{c}@{m}"));
    }
    if let Some(c) = country {
        keys.push(format!("{lang}_{c}"));
    }
    if let Some(m) = modifier {
        keys.push(format!("{lang}@{m}"));
    }
    keys.push(lang.to_string());
    keys
}

/// The user's locale for messages, as `setlocale` would pick it.
fn current_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .find(|v| !v.is_empty())
        .unwrap_or_default()
}

impl Entry {
    /// The name in the first of `keys`' locales that has one, or the plain
    /// one.
    pub fn name_in(&self, keys: &[String]) -> Option<&str> {
        let local = keys.iter().find_map(|k| {
            self.names
                .iter()
                .find(|(l, n)| l == k && !n.trim().is_empty())
                .map(|(_, n)| n.as_str())
        });
        local
            .or(self.name.as_deref())
            .map(str::trim)
            .filter(|n| !n.is_empty())
    }

    /// Whether a launcher shows on this desktop (`XDG_CURRENT_DESKTOP`,
    /// colon-separated).
    pub fn shows_in(&self, current_desktop: &str) -> bool {
        let current: Vec<&str> = current_desktop
            .split(':')
            .filter(|d| !d.is_empty())
            .collect();
        let has = |list: &[String]| {
            current
                .iter()
                .any(|d| list.iter().any(|l| l.eq_ignore_ascii_case(d)))
        };
        if !self.only_show_in.is_empty() && !has(&self.only_show_in) {
            return false;
        }
        !has(&self.not_show_in)
    }
}

/// Whether a `TryExec` program is there: a path that exists, or a name
/// on `PATH`.
fn program_exists(program: &str, path_var: &str) -> bool {
    let program = program.trim();
    if program.is_empty() {
        return true;
    }
    if program.contains('/') {
        return Path::new(program).is_file();
    }
    path_var
        .split(':')
        .filter(|d| !d.is_empty())
        .any(|d| Path::new(d).join(program).is_file())
}

/// Desktop files by their desktop file id: the path under `applications/`
/// with `/` turned into `-`, like `kde4-okular.desktop`. A file in an
/// earlier folder wins, hidden or not, as desktops do it.
fn desktop_entries(dirs: &[PathBuf]) -> Vec<(String, Entry)> {
    fn walk(
        dir: &Path,
        prefix: &str,
        depth: u8,
        seen: &mut HashSet<String>,
        out: &mut Vec<(String, Entry)>,
    ) {
        let Ok(read) = std::fs::read_dir(dir) else {
            return;
        };
        let mut files: Vec<_> = read.flatten().collect();
        files.sort_by_key(|f| f.file_name());
        for f in files {
            let Some(file) = f.file_name().to_str().map(String::from) else {
                continue;
            };
            // Follows links, as Snap's and Flatpak's launchers are links.
            let Ok(meta) = std::fs::metadata(f.path()) else {
                continue;
            };
            if meta.is_dir() {
                if depth < 3 {
                    walk(&f.path(), &format!("{prefix}{file}-"), depth + 1, seen, out);
                }
                continue;
            }
            if !file.ends_with(".desktop") {
                continue;
            }
            let id = format!("{prefix}{file}");
            if !seen.insert(id.clone()) {
                continue;
            }
            // Desktop files are small; a huge one isn't one.
            if meta.len() > 256 * 1024 {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(f.path()) {
                out.push((id, parse_entry(&text)));
            }
        }
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for dir in dirs {
        walk(dir, "", 0, &mut seen, &mut out);
    }
    out
}

/// Lower-case, without `.desktop`, as profiles compare app ids.
fn norm(s: &str) -> String {
    let s = s.trim().to_ascii_lowercase();
    s.strip_suffix(".desktop").unwrap_or(&s).to_string()
}

fn last_part(s: &str) -> &str {
    s.rsplit('.').next().unwrap_or(s)
}

/// What the lister needs to know about this computer, so tests can set it.
pub struct Env {
    pub bridge: Bridge,
    pub current_desktop: String,
    pub locale: String,
    pub path: String,
}

impl Env {
    fn from_system(focus_source: &str) -> Self {
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        Env {
            bridge: Bridge::guess(
                focus_source,
                &var("XDG_CURRENT_DESKTOP"),
                &var("XDG_SESSION_TYPE"),
                !var("DISPLAY").is_empty(),
            ),
            current_desktop: var("XDG_CURRENT_DESKTOP"),
            locale: current_locale(),
            path: var("PATH"),
        }
    }
}

/// Where each id in `recent` (newest first) sits among the launchers,
/// given as (normalized desktop id, window class): an exact desktop id or
/// class first, else the last dotted part of one equal to the other, as
/// profiles match.
fn recent_ranks(recent: &[String], apps: &[(String, Option<String>)]) -> Vec<Option<usize>> {
    let mut ranks = vec![None; apps.len()];
    for (rank, raw) in recent.iter().enumerate() {
        let r = norm(raw);
        if r.is_empty() {
            continue;
        }
        let exact = |(id, class): &(String, Option<String>)| {
            *id == r || class.as_deref().is_some_and(|c| norm(c) == r)
        };
        let loose = |(id, class): &(String, Option<String>)| {
            [Some(id.as_str()), class.as_deref()]
                .into_iter()
                .flatten()
                .map(norm)
                .any(|n| last_part(&n) == r || last_part(&r) == n)
        };
        let found = apps
            .iter()
            .position(exact)
            .or_else(|| apps.iter().position(loose));
        if let Some(i) = found {
            ranks[i].get_or_insert(rank);
        }
    }
    ranks
}

/// The launchers a person can use here, as apps for the add list, by name.
pub fn from_entries(
    entries: Vec<(String, Entry)>,
    recent: &[String],
    config: &Config,
    env: &Env,
) -> Vec<App> {
    let keys = locale_keys(&env.locale);
    let mut kept: Vec<(String, Entry, String)> = Vec::new();
    for (desktop_id, e) in entries {
        let usable = e.kind.as_deref() == Some("Application")
            && !e.no_display
            && !e.hidden
            // A terminal program's windows are the terminal's, so a
            // profile for it would never come into use.
            && !e.terminal
            && e.shows_in(&env.current_desktop)
            && e
                .try_exec
                .as_deref()
                .is_none_or(|p| program_exists(p, &env.path));
        if !usable {
            continue;
        }
        let id = norm(&desktop_id);
        let class = e.wm_class.as_deref().map(norm);
        if OWN.contains(&id.as_str()) || class.as_deref().is_some_and(|c| OWN.contains(&c)) {
            continue;
        }
        let Some(name) = e.name_in(&keys).map(String::from) else {
            continue;
        };
        kept.push((desktop_id, e, name));
    }

    let ids: Vec<(String, Option<String>)> = kept
        .iter()
        .map(|(d, e, _)| (norm(d), e.wm_class.clone()))
        .collect();
    let ranks = recent_ranks(recent, &ids);

    let mut out: Vec<App> = Vec::with_capacity(kept.len());
    let mut taken = HashSet::new();
    for ((desktop_id, e, name), recent) in kept.into_iter().zip(ranks) {
        let bare = desktop_id
            .strip_suffix(".desktop")
            .unwrap_or(&desktop_id)
            .to_string();
        let class = e
            .wm_class
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty());
        let id = match (env.bridge, class) {
            (Bridge::X11, Some(c)) => c.to_string(),
            _ => bare.clone(),
        };
        // Two launchers for the same windows would make the same profile.
        if !taken.insert(norm(&id)) {
            continue;
        }
        let profile = [Some(id.as_str()), Some(bare.as_str()), class]
            .into_iter()
            .flatten()
            .map(|i| config.profile_for(i, ""))
            .find(|p| *p != ALL_APPS)
            .map(String::from);
        let preset = [Some(bare.as_str()), class]
            .into_iter()
            .flatten()
            .find_map(crate::presets::for_app)
            .map(|p| p.name.to_string());
        out.push(App {
            id,
            desktop_id,
            name,
            icon: e
                .icon
                .map(|i| i.trim().to_string())
                .filter(|i| !i.is_empty()),
            preset,
            profile,
            recent,
        });
    }
    out.sort_by_cached_key(|a| (a.name.to_lowercase(), a.desktop_id.clone()));
    out
}

/// [`from_entries`] with the launchers on this computer. `focus_source` is
/// the service's ("gnome-shell", "x11", or empty).
pub fn installed(recent: &[String], config: &Config, focus_source: &str) -> Vec<App> {
    let env = Env::from_system(focus_source);
    from_entries(desktop_entries(&application_dirs()), recent, config, &env)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(bridge: Bridge) -> Env {
        Env {
            bridge,
            current_desktop: "ubuntu:GNOME".into(),
            locale: "de_DE.UTF-8".into(),
            path: "/usr/bin:/bin".into(),
        }
    }

    fn entry(id: &str, text: &str) -> (String, Entry) {
        (id.to_string(), parse_entry(text))
    }

    fn launchers() -> Vec<(String, Entry)> {
        let app =
            |id: &str, rest: &str| entry(id, &format!("[Desktop Entry]\nType=Application\n{rest}"));
        vec![
            app(
                "org.gnome.Nautilus.desktop",
                "Name=Files\nName[de]=Dateien\nIcon=org.gnome.Nautilus\n",
            ),
            app(
                "code.desktop",
                "Name=Visual Studio Code\nStartupWMClass=Code\nIcon=vscode\n[Desktop Action new]\nName=New Window\n",
            ),
            app("com.slack.Slack.desktop", "Name=Slack\nStartupWMClass=Slack\n"),
            app("firefox_firefox.desktop", "Name=Firefox\nStartupWMClass=firefox\n"),
            app("org.gnome.Ptyxis.desktop", "Name=Terminal\n"),
            app("heymouse.desktop", "Name=HeyMouse\nStartupWMClass=heymouse-app\n"),
            app("vim.desktop", "Name=Vim\nTerminal=true\n"),
            app("hidden.desktop", "Name=Hidden\nNoDisplay=true\n"),
            app("kde-only.desktop", "Name=KDE thing\nOnlyShowIn=KDE;\n"),
            app("not-gnome.desktop", "Name=Not here\nNotShowIn=GNOME;\n"),
            app("gone.desktop", "Name=Gone\nTryExec=/nowhere/gone\n"),
            app("nameless.desktop", "Icon=x\n"),
            entry(
                "link.desktop",
                "[Desktop Entry]\nType=Link\nName=A link\nURL=https://example.com\n",
            ),
        ]
    }

    fn config_with(profiles: &str) -> Config {
        Config::from_toml(&(Config::default().to_toml() + profiles)).unwrap()
    }

    fn find<'a>(apps: &'a [App], name: &str) -> &'a App {
        apps.iter().find(|a| a.name == name).unwrap()
    }

    #[test]
    fn desktop_files_are_read_for_their_main_group() {
        let e = parse_entry("# hi\n[Desktop Action x]\nName=Wrong\n[Desktop Entry]\nType=Application\nName = Spaced\nName=Right\nName[pt_BR]=Certo\nStartupWMClass=right-class\nIcon=right\\sicon\nOnlyShowIn=GNOME;Unity;\nNoDisplay=false\nHidden=true\n");
        assert_eq!(e.kind.as_deref(), Some("Application"));
        assert_eq!(e.name.as_deref(), Some("Spaced"));
        assert_eq!(e.names, [("pt_BR".to_string(), "Certo".to_string())]);
        assert_eq!(e.wm_class.as_deref(), Some("right-class"));
        assert_eq!(e.icon.as_deref(), Some("right icon"));
        assert_eq!(e.only_show_in, ["GNOME", "Unity"]);
        assert!(!e.no_display);
        assert!(e.hidden);
    }

    #[test]
    fn names_follow_the_locale() {
        assert_eq!(
            locale_keys("pt_BR.UTF-8@euro"),
            ["pt_BR@euro", "pt_BR", "pt@euro", "pt"]
        );
        assert_eq!(locale_keys("de"), ["de"]);
        assert!(locale_keys("C.UTF-8").is_empty());
        assert!(locale_keys("").is_empty());
        let e = parse_entry(
            "[Desktop Entry]\nName=Files\nName[de]=Dateien\nName[pt_BR]=Arquivos\nName[fr]=\n",
        );
        assert_eq!(e.name_in(&locale_keys("de_AT.UTF-8")), Some("Dateien"));
        assert_eq!(e.name_in(&locale_keys("pt_BR.UTF-8")), Some("Arquivos"));
        assert_eq!(e.name_in(&locale_keys("fr_FR.UTF-8")), Some("Files"));
        assert_eq!(e.name_in(&locale_keys("en_US.UTF-8")), Some("Files"));
    }

    #[test]
    fn only_launchers_people_can_use_here_are_listed() {
        let apps = from_entries(launchers(), &[], &Config::default(), &env(Bridge::Shell));
        let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
        // By name; Dateien is Files in German.
        assert_eq!(
            names,
            [
                "Dateien",
                "Firefox",
                "Slack",
                "Terminal",
                "Visual Studio Code"
            ]
        );
        assert_eq!(
            find(&apps, "Dateien").icon.as_deref(),
            Some("org.gnome.Nautilus")
        );
        assert_eq!(
            find(&apps, "Dateien").desktop_id,
            "org.gnome.Nautilus.desktop"
        );
    }

    #[test]
    fn on_gnome_profiles_match_the_desktop_file_id() {
        let apps = from_entries(launchers(), &[], &Config::default(), &env(Bridge::Shell));
        assert_eq!(find(&apps, "Firefox").id, "firefox_firefox");
        assert_eq!(find(&apps, "Visual Studio Code").id, "code");
        assert_eq!(find(&apps, "Terminal").id, "org.gnome.Ptyxis");

        // What the Shell extension reports for these windows (Shell's app
        // id) picks the profile made from the launcher.
        for (name, reported) in [
            ("Firefox", "firefox_firefox.desktop"),
            ("Terminal", "org.gnome.Ptyxis.desktop"),
            ("Slack", "com.slack.Slack.desktop"),
            ("Visual Studio Code", "code.desktop"),
        ] {
            let config = config_with(&format!(
                "[profiles.p]\nname = \"{name}\"\nkind = \"app\"\nmatch = \"{}\"\n",
                find(&apps, name).id
            ));
            assert_eq!(config.profile_for(reported, ""), "p", "{name}");
        }
    }

    #[test]
    fn on_x11_profiles_match_the_window_class() {
        let apps = from_entries(launchers(), &[], &Config::default(), &env(Bridge::X11));
        assert_eq!(find(&apps, "Firefox").id, "firefox");
        assert_eq!(find(&apps, "Visual Studio Code").id, "Code");
        // No StartupWMClass: the desktop file id, which GTK apps use as
        // their class too.
        assert_eq!(find(&apps, "Terminal").id, "org.gnome.Ptyxis");
        for (name, class) in [("Firefox", "firefox"), ("Visual Studio Code", "Code")] {
            let config = config_with(&format!(
                "[profiles.p]\nname = \"{name}\"\nkind = \"app\"\nmatch = \"{}\"\n",
                find(&apps, name).id
            ));
            assert_eq!(config.profile_for(class, ""), "p", "{name}");
        }
    }

    #[test]
    fn the_bridge_follows_the_focus_source_then_the_session() {
        assert_eq!(Bridge::guess("gnome-shell", "", "x11", true), Bridge::Shell);
        assert_eq!(
            Bridge::guess("x11", "ubuntu:GNOME", "x11", true),
            Bridge::X11
        );
        assert_eq!(
            Bridge::guess("", "ubuntu:GNOME", "wayland", false),
            Bridge::Shell
        );
        assert_eq!(Bridge::guess("", "XFCE", "x11", true), Bridge::X11);
        assert_eq!(Bridge::guess("", "KDE", "wayland", true), Bridge::Shell);
    }

    #[test]
    fn apps_with_profiles_are_marked() {
        // Profiles made from the recent list earlier: a window class and a
        // reported desktop id.
        let config = config_with(
            "[profiles.vscode]\nname = \"VS Code\"\nkind = \"app\"\nmatch = \"Code\"\n\
             [profiles.term]\nname = \"Terminal\"\nkind = \"app\"\nmatch = \"org.gnome.Ptyxis.desktop\"\n",
        );
        let apps = from_entries(launchers(), &[], &config, &env(Bridge::Shell));
        assert_eq!(
            find(&apps, "Visual Studio Code").profile.as_deref(),
            Some("vscode")
        );
        assert_eq!(find(&apps, "Terminal").profile.as_deref(), Some("term"));
        assert_eq!(find(&apps, "Slack").profile, None);
    }

    #[test]
    fn recent_apps_are_found_among_launchers() {
        let recent: Vec<String> = [
            "app.heymouse.HeyMouse",
            // Windows with no launcher, like the desktop icons window.
            "com.rastersoft.ding",
            "local.actionring.ActionRing",
            "org.gnome.Ptyxis.desktop",
            "Code",
            "slack",
            "org.gnome.Ptyxis.desktop",
        ]
        .map(String::from)
        .into();
        let apps = from_entries(
            launchers(),
            &recent,
            &Config::default(),
            &env(Bridge::Shell),
        );
        assert_eq!(find(&apps, "Terminal").recent, Some(3));
        assert_eq!(find(&apps, "Visual Studio Code").recent, Some(4));
        assert_eq!(find(&apps, "Slack").recent, Some(5));
        assert_eq!(find(&apps, "Firefox").recent, None);
        assert!(apps.iter().all(|a| a.name != "HeyMouse"));
    }

    #[test]
    fn presets_come_from_the_id_or_the_class() {
        let apps = from_entries(launchers(), &[], &Config::default(), &env(Bridge::Shell));
        let preset = |name: &str| find(&apps, name).preset.clone();
        assert_eq!(preset("Terminal").as_deref(), Some("Terminal"));
        assert_eq!(preset("Visual Studio Code").as_deref(), Some("VS Code"));
        assert_eq!(preset("Firefox").as_deref(), Some("Browser"));
        assert_eq!(preset("Slack").as_deref(), Some("Slack"));
    }

    #[test]
    fn earlier_folders_win_and_subfolders_get_dashed_ids() {
        let root = std::env::temp_dir().join(format!("heymouse-apps-{}", std::process::id()));
        let a = root.join("a");
        let b = root.join("b");
        std::fs::create_dir_all(a.join("kde4")).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let app = |name: &str, more: &str| {
            format!("[Desktop Entry]\nType=Application\nName={name}\n{more}")
        };
        std::fs::write(a.join("x.desktop"), app("Hidden", "Hidden=true\n")).unwrap();
        std::fs::write(b.join("x.desktop"), app("X", "")).unwrap();
        std::fs::write(b.join("y.desktop"), app("Y", "")).unwrap();
        std::fs::write(a.join("kde4/okular.desktop"), app("Okular", "")).unwrap();
        std::fs::write(b.join("notes.txt"), "not one").unwrap();
        let entries = desktop_entries(&[a, b]);
        std::fs::remove_dir_all(&root).unwrap();
        let ids: Vec<&str> = entries.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["kde4-okular.desktop", "x.desktop", "y.desktop"]);
        let apps = from_entries(entries, &[], &Config::default(), &env(Bridge::Shell));
        let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Okular", "Y"]);
    }
}
