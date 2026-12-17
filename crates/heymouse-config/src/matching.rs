//! Choosing the profile for the app or website in front.
//!
//! The order is: a site profile, then an app profile, then All apps.
//!
//! **Sites.** The host is lower-cased and loses any port and trailing dot.
//! A site profile for `github.com` matches `github.com` and every host
//! under it, like `gist.github.com` or `www.github.com`, but not
//! `notgithub.com`. When several match, the longest one wins, so
//! `docs.google.com` beats `google.com`.
//!
//! **Apps.** Desktops name apps differently: GNOME gives an app id like
//! `org.mozilla.firefox`, X11 a window class like `firefox`, and some add
//! `.desktop`. Names are compared lower-cased, without `.desktop`. An
//! exact match wins. Otherwise the last dotted part of one may equal the
//! other, so a profile for `firefox` also matches `org.mozilla.firefox`.
//!
//! Ties go to the profile whose id sorts first, so the result never
//! depends on the order profiles were read in.

use crate::schema::{Config, ProfileKind, ALL_APPS};

/// Lower-case host without port, trailing dot, or a leading `*.` in a
/// profile's pattern.
fn host(s: &str) -> String {
    let s = s.trim().to_ascii_lowercase();
    let s = s.strip_prefix("*.").unwrap_or(&s);
    // An IPv6 literal keeps its colons; anything else loses a port.
    let s = if s.starts_with('[') {
        s.split(']')
            .next()
            .map(|h| format!("{h}]"))
            .unwrap_or_default()
    } else {
        s.split(':').next().unwrap_or_default().to_string()
    };
    s.trim_end_matches('.').to_string()
}

fn app(s: &str) -> String {
    let s = s.trim().to_ascii_lowercase();
    s.strip_suffix(".desktop").unwrap_or(&s).to_string()
}

fn last_part(s: &str) -> &str {
    s.rsplit('.').next().unwrap_or(s)
}

/// How well a site profile's pattern fits `focused`: the pattern's length
/// when it matches, so the longest wins.
fn site_score(pattern: &str, focused: &str) -> Option<usize> {
    let p = host(pattern);
    if p.is_empty() {
        return None;
    }
    let matches = focused == p
        || (focused.len() > p.len()
            && focused.ends_with(&p)
            && focused.as_bytes()[focused.len() - p.len() - 1] == b'.');
    matches.then_some(p.len())
}

/// 2 for an exact name, 1 when only the last dotted part lines up.
fn app_score(pattern: &str, focused: &str) -> Option<u8> {
    let p = app(pattern);
    if p.is_empty() {
        return None;
    }
    if p == focused {
        Some(2)
    } else if last_part(&p) == focused || last_part(focused) == p {
        Some(1)
    } else {
        None
    }
}

impl Config {
    /// The id of the profile for this app and site. `site` is empty when
    /// the app isn't a browser or the bridge doesn't know the page. Always
    /// returns an id that's in the file, or `all`.
    pub fn profile_for(&self, app_id: &str, site: &str) -> &str {
        let site = host(site);
        let app_id = app(app_id);

        if !site.is_empty() {
            // max_by_key keeps the last of equal scores, so walk the ids
            // backwards to let the first id win a tie.
            let best = self
                .profiles
                .iter()
                .rev()
                .filter(|(_, p)| p.kind == ProfileKind::Site)
                .filter_map(|(id, p)| site_score(&p.matches, &site).map(|s| (id, s)))
                .max_by_key(|(_, s)| *s);
            if let Some((id, _)) = best {
                return id;
            }
        }
        if !app_id.is_empty() {
            let best = self
                .profiles
                .iter()
                .rev()
                .filter(|(_, p)| p.kind == ProfileKind::App)
                .filter_map(|(id, p)| app_score(&p.matches, &app_id).map(|s| (id, s)))
                .max_by_key(|(_, s)| *s);
            if let Some((id, _)) = best {
                return id;
            }
        }
        ALL_APPS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Profile;

    fn with(profiles: &[(&str, ProfileKind, &str)]) -> Config {
        let mut c = Config::default();
        for (id, kind, m) in profiles {
            c.profiles.insert(
                id.to_string(),
                Profile {
                    name: id.to_string(),
                    kind: *kind,
                    matches: m.to_string(),
                    parent: None,
                    buttons: Default::default(),
                    gestures: Default::default(),
                    ring: Default::default(),
                },
            );
        }
        c
    }

    use ProfileKind::{App, Site};

    #[test]
    fn nothing_in_front_is_all_apps() {
        let c = with(&[("firefox", App, "firefox")]);
        assert_eq!(c.profile_for("", ""), "all");
        assert_eq!(c.profile_for("org.gnome.Nautilus", ""), "all");
    }

    #[test]
    fn site_beats_app_beats_all() {
        let c = with(&[("firefox", App, "firefox"), ("github", Site, "github.com")]);
        assert_eq!(c.profile_for("firefox", "github.com"), "github");
        assert_eq!(c.profile_for("firefox", "example.org"), "firefox");
        assert_eq!(c.profile_for("firefox", ""), "firefox");
        assert_eq!(c.profile_for("code", "github.com"), "github");
    }

    #[test]
    fn sites_match_hosts_under_them_only() {
        let c = with(&[("github", Site, "GitHub.com")]);
        for h in [
            "github.com",
            "gist.github.com",
            "WWW.GITHUB.COM.",
            "github.com:443",
        ] {
            assert_eq!(c.profile_for("firefox", h), "github", "{h}");
        }
        for h in ["notgithub.com", "github.com.evil.example", "hub.com"] {
            assert_eq!(c.profile_for("firefox", h), "all", "{h}");
        }
    }

    #[test]
    fn longest_site_wins() {
        let c = with(&[
            ("google", Site, "google.com"),
            ("docs", Site, "docs.google.com"),
            ("wild", Site, "*.google.com"),
        ]);
        assert_eq!(c.profile_for("chrome", "docs.google.com"), "docs");
        assert_eq!(c.profile_for("chrome", "mail.google.com"), "google");
    }

    #[test]
    fn app_names_from_different_desktops() {
        let c = with(&[
            ("ff", App, "firefox"),
            ("files", App, "org.gnome.Nautilus.desktop"),
        ]);
        assert_eq!(c.profile_for("org.mozilla.firefox", ""), "ff");
        assert_eq!(c.profile_for("Firefox", ""), "ff");
        assert_eq!(c.profile_for("firefox.desktop", ""), "ff");
        assert_eq!(c.profile_for("org.gnome.Nautilus", ""), "files");
        assert_eq!(c.profile_for("nautilus", ""), "files");
        assert_eq!(c.profile_for("org.gnome.Terminal", ""), "all");
    }

    #[test]
    fn exact_app_name_beats_last_part() {
        let c = with(&[
            ("a-short", App, "code"),
            ("b-exact", App, "com.visualstudio.code"),
        ]);
        assert_eq!(c.profile_for("com.visualstudio.code", ""), "b-exact");
        assert_eq!(c.profile_for("code", ""), "a-short");
    }

    #[test]
    fn ties_go_to_the_first_id() {
        let c = with(&[("b", App, "firefox"), ("a", App, "firefox")]);
        assert_eq!(c.profile_for("firefox", ""), "a");
        let c = with(&[("b", Site, "x.com"), ("a", Site, "x.com")]);
        assert_eq!(c.profile_for("", "x.com"), "a");
    }

    #[test]
    fn all_apps_and_empty_patterns_never_match_by_name() {
        let c = with(&[("empty", App, "  ")]);
        assert_eq!(c.profile_for("all", ""), "all");
        assert_eq!(c.profile_for("anything", ""), "all");
    }
}
