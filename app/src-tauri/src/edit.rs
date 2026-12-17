//! Reading the settings for the screens that change them, and changing them.
//!
//! The window gets the whole settings file as data (`Settings`), works out
//! what each control does in a profile itself, and sends back one small
//! change at a time (`Edit`). Each change is made on the service's latest
//! settings, checked with the same `heymouse-config` crate the service uses,
//! and handed back with `SetConfig`, so a bad value never reaches the file.

use std::collections::BTreeMap;

use heymouse_config::{
    Binding, ButtonSlot, Config, GestureSlot, Profile, ProfileKind, RingSlot, ALL_APPS,
};
use serde::{Deserialize, Serialize};

/// One thing a control can be set to, as the action picker lists it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// The binding as the settings file writes it, such as `key:Ctrl+C`.
    pub binding: String,
    pub label: String,
    /// The keys of a keyboard shortcut, for showing as key caps. Empty for
    /// anything that isn't one.
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub name: String,
    pub choices: Vec<Choice>,
}

/// Everything the editing screens need.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// The settings file, as data. Bindings are in their text form.
    pub config: Config,
    /// A name for people for every binding in `config` and in `catalog`.
    pub labels: BTreeMap<String, String>,
    /// What a button or a gesture can be set to, in groups.
    pub catalog: Vec<Group>,
    /// All apps as HeyMouse comes, so the window can tell what was changed.
    pub defaults: Profile,
    /// The id of the profile in use now.
    pub active_profile: String,
}

// The picker's groups, in the order the app design lists them. Only
// actions the service carries out today are here.
const CATALOG: &[(&str, &[&str])] = &[
    (
        "Mouse",
        &[
            "click:right",
            "click:middle",
            "click:back",
            "click:forward",
            "click:left",
            "scroll:up",
            "scroll:down",
            "scroll:left",
            "scroll:right",
        ],
    ),
    (
        "HeyMouse",
        &["ring", "gestures", "scroll-mode", "dpi-cycle"],
    ),
    (
        "Desktop",
        &[
            "key:Super",
            "overview:show",
            "overview:hide",
            "key:Super+A",
            "key:Super+D",
            "key:Super+PageUp",
            "key:Super+PageDown",
            "key:Super+L",
            "key:Print",
        ],
    ),
    (
        "Navigate",
        &[
            "key:Alt+Left",
            "key:Alt+Right",
            "key:Ctrl+Tab",
            "key:Ctrl+PageUp",
            "key:Ctrl+PageDown",
            "key:Ctrl+Shift+T",
        ],
    ),
    (
        "Edit",
        &[
            "key:Ctrl+C",
            "key:Ctrl+V",
            "key:Ctrl+X",
            "key:Ctrl+Z",
            "key:Ctrl+Shift+Z",
            "key:Ctrl+F",
        ],
    ),
    (
        "Media",
        &[
            "media:play-pause",
            "media:next",
            "media:previous",
            "media:volume-up",
            "media:volume-down",
            "media:mute",
            "media:mic-mute",
            "media:brightness-up",
            "media:brightness-down",
        ],
    ),
    ("Other", &["none"]),
];

/// A name for people. Unlike [`Binding::label`], "do nothing" has one.
pub fn label(binding: &Binding) -> String {
    match binding.label() {
        l if l.is_empty() => "Do nothing".into(),
        l => l,
    }
}

fn keys(binding: &Binding) -> Vec<String> {
    let text = binding.to_string();
    match text.strip_prefix("key:") {
        Some(k) => k.split('+').map(str::to_owned).collect(),
        None => Vec::new(),
    }
}

pub fn catalog() -> Vec<Group> {
    CATALOG
        .iter()
        .map(|(name, items)| Group {
            name: (*name).into(),
            choices: items
                .iter()
                .map(|text| {
                    let b: Binding = text.parse().expect("catalog bindings parse");
                    Choice {
                        binding: b.to_string(),
                        label: label(&b),
                        keys: keys(&b),
                    }
                })
                .collect(),
        })
        .collect()
}

pub fn settings(config: Config, active_profile: String) -> Settings {
    let catalog = catalog();
    let mut labels = BTreeMap::new();
    let defaults = Profile::all_apps();
    for p in config.profiles.values().chain([&defaults]) {
        for b in p
            .buttons
            .values()
            .chain(p.gestures.values())
            .chain(p.ring.values())
        {
            labels.insert(b.to_string(), label(b));
        }
    }
    for g in &catalog {
        for c in &g.choices {
            labels.insert(c.binding.clone(), c.label.clone());
        }
    }
    Settings {
        config,
        labels,
        catalog,
        defaults: Profile::all_apps(),
        active_profile,
    }
}

/// One change from the window. A `binding` of `None` takes the profile's
/// own setting away, so the control does what the profile it falls back to
/// does. In All apps, which falls back to nothing, it puts the default back.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Edit {
    Button {
        profile: String,
        slot: ButtonSlot,
        binding: Option<String>,
    },
    Gesture {
        profile: String,
        slot: GestureSlot,
        binding: Option<String>,
    },
    Ring {
        profile: String,
        slot: RingSlot,
        binding: Option<String>,
    },
    /// One of the settings that hold for every app, by its dotted path in the
    /// file, like `haptics.events.ring.on`. Only the paths in [`SETTINGS`]
    /// can be set, and the value must have the type the file wants there.
    Setting {
        path: String,
        value: serde_json::Value,
    },
    /// A new profile for an app, by its app id or window class. It starts
    /// as All apps, plus HeyMouse's preset for the app if it has one.
    AddProfile {
        name: String,
        #[serde(rename = "match")]
        matches: String,
    },
    /// Takes a profile away. Profiles that fell back to it fall back to
    /// what it fell back to. All apps can't be taken away.
    RemoveProfile { profile: String },
}

/// The settings outside profiles that the window may change.
const SETTINGS: &[&str] = &["pointer", "scroll", "thumb_wheel", "haptics"];

fn set_setting(config: &mut Config, path: &str, value: serde_json::Value) -> Result<(), String> {
    let keys: Vec<&str> = path.split('.').collect();
    if keys.len() < 2 || !SETTINGS.contains(&keys[0]) {
        return Err(format!("\"{path}\" isn't a setting the window can change"));
    }
    let mut tree = serde_json::to_value(&*config).map_err(|e| e.to_string())?;
    let (last, parents) = keys.split_last().expect("two keys or more");
    let mut node = &mut tree;
    for k in parents {
        node = node
            .get_mut(*k)
            .filter(|n| n.is_object())
            .ok_or_else(|| format!("there's no setting \"{path}\""))?;
    }
    let slot = node
        .get_mut(*last)
        .ok_or_else(|| format!("there's no setting \"{path}\""))?;
    if slot.is_object() || slot.is_array() {
        return Err(format!("\"{path}\" is a group, not one setting"));
    }
    *slot = value;
    *config = serde_json::from_value(tree).map_err(|e| format!("{path}: {e}"))?;
    Ok(())
}

fn parse(text: &str) -> Result<Binding, String> {
    text.parse::<Binding>().map_err(|e| e.to_string())
}

/// Sets or clears `slot` in `map`, as [`Edit`] describes.
fn put<K: Ord + Copy>(
    map: &mut BTreeMap<K, Binding>,
    slot: K,
    binding: Option<Binding>,
    default: Option<&Binding>,
) {
    match (binding, default) {
        (Some(b), _) => {
            map.insert(slot, b);
        }
        // All apps: back to how HeyMouse comes.
        (None, Some(d)) => {
            map.insert(slot, d.clone());
        }
        (None, None) => {
            map.remove(&slot);
        }
    }
}

/// A profile id from an app id: its last dotted part, in lower case, with
/// anything but letters, digits and dashes turned into dashes. A number is
/// added when the id is taken.
fn new_id(config: &Config, matches: &str) -> String {
    let base: String = matches
        .trim()
        .trim_end_matches(".desktop")
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let base = base.trim_matches('-');
    let base = if base.is_empty() || base == ALL_APPS {
        "app"
    } else {
        base
    };
    let mut id = base.to_string();
    let mut n = 2;
    while config.profiles.contains_key(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

fn add_profile(config: &mut Config, name: &str, matches: &str) -> Result<(), String> {
    let name = name.trim();
    let matches = matches.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err("a profile needs a short name".into());
    }
    if matches.is_empty()
        || matches.len() > 200
        || matches.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!("\"{matches:.40}\" isn't an app id"));
    }
    let same = |m: &str| {
        let norm = |s: &str| {
            s.to_ascii_lowercase()
                .trim_end_matches(".desktop")
                .to_string()
        };
        norm(m) == norm(matches)
    };
    if let Some(p) = config
        .profiles
        .values()
        .find(|p| p.kind == ProfileKind::App && same(&p.matches))
    {
        return Err(format!("{} already has a profile", p.name));
    }
    let id = new_id(config, matches);
    config.profiles.insert(
        id.clone(),
        Profile {
            name: name.to_string(),
            kind: ProfileKind::App,
            matches: matches.to_string(),
            parent: None,
            buttons: BTreeMap::new(),
            gestures: BTreeMap::new(),
            ring: BTreeMap::new(),
        },
    );
    if let Some(preset) = crate::presets::for_app(matches) {
        for e in preset.edits(&id) {
            apply(config, e)?;
        }
    }
    Ok(())
}

fn remove_profile(config: &mut Config, id: &str) -> Result<(), String> {
    if id == ALL_APPS {
        return Err("All apps can't be taken away".into());
    }
    let gone = config
        .profiles
        .remove(id)
        .ok_or_else(|| format!("there's no profile \"{id}\""))?;
    for p in config.profiles.values_mut() {
        if p.parent.as_deref() == Some(id) {
            p.parent = gone.parent.clone();
        }
    }
    Ok(())
}

/// Makes `edit` on `config` and checks the result. A refused edit leaves
/// `config` as it was.
pub fn apply(config: &mut Config, edit: Edit) -> Result<(), String> {
    match &edit {
        Edit::AddProfile { name, matches } => {
            let mut next = config.clone();
            add_profile(&mut next, name, matches)?;
            next.validate().map_err(|e| e.to_string())?;
            *config = next;
            return Ok(());
        }
        Edit::RemoveProfile { profile } => {
            let mut next = config.clone();
            remove_profile(&mut next, profile)?;
            next.validate().map_err(|e| e.to_string())?;
            *config = next;
            return Ok(());
        }
        _ => {}
    }
    let defaults = Profile::all_apps();
    let profile_id = match &edit {
        Edit::Button { profile, .. }
        | Edit::Gesture { profile, .. }
        | Edit::Ring { profile, .. } => profile.clone(),
        Edit::Setting { path, value } => {
            let mut next = config.clone();
            set_setting(&mut next, path, value.clone())?;
            next.validate().map_err(|e| e.to_string())?;
            *config = next;
            return Ok(());
        }
        Edit::AddProfile { .. } | Edit::RemoveProfile { .. } => unreachable!("handled above"),
    };
    let is_all = profile_id == ALL_APPS;
    let profile = config
        .profiles
        .get_mut(&profile_id)
        .ok_or_else(|| format!("there's no profile \"{profile_id}\""))?;

    match edit {
        Edit::Button { slot, binding, .. } => {
            let b = binding.as_deref().map(parse).transpose()?;
            if slot == ButtonSlot::ThumbWheel {
                if !matches!(b, None | Some(Binding::HorizontalScroll)) {
                    return Err("the thumb wheel only scrolls sideways for now".into());
                }
            } else if matches!(
                b,
                Some(Binding::HorizontalScroll | Binding::Zoom)
                    | Some(Binding::Action(heymouse_actions::Action::SwitchProfile(_)))
            ) {
                return Err("a button can't be set to that".into());
            }
            let d = is_all.then(|| defaults.buttons.get(&slot)).flatten();
            put(&mut profile.buttons, slot, b, d);
        }
        Edit::Gesture { slot, binding, .. } => {
            let b = binding.as_deref().map(parse).transpose()?;
            if matches!(
                b,
                Some(
                    Binding::Gestures
                        | Binding::HorizontalScroll
                        | Binding::Zoom
                        | Binding::Action(heymouse_actions::Action::OpenRing)
                )
            ) {
                return Err("a gesture can't be set to that".into());
            }
            let d = is_all.then(|| defaults.gestures.get(&slot)).flatten();
            put(&mut profile.gestures, slot, b, d);
        }
        Edit::Ring { slot, binding, .. } => {
            let b = binding.as_deref().map(parse).transpose()?;
            if matches!(b, Some(ref x) if !matches!(x, Binding::Action(_)))
                || matches!(b, Some(Binding::Action(heymouse_actions::Action::OpenRing)))
            {
                return Err("a ring slot can't be set to that".into());
            }
            let d = is_all.then(|| defaults.ring.get(&slot)).flatten();
            put(&mut profile.ring, slot, b, d);
        }
        Edit::Setting { .. } | Edit::AddProfile { .. } | Edit::RemoveProfile { .. } => {
            unreachable!("handled above")
        }
    }
    config.validate().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = r#"
[profiles.code]
name = "VS Code"
kind = "app"
match = "code"
buttons = { back = "key:Ctrl+Z" }
"#;

    fn with_code() -> Config {
        Config::from_toml(&(Config::default().to_toml() + CODE)).unwrap()
    }

    fn button(profile: &str, slot: ButtonSlot, binding: Option<&str>) -> Edit {
        Edit::Button {
            profile: profile.into(),
            slot,
            binding: binding.map(Into::into),
        }
    }

    #[test]
    fn catalog_bindings_are_written_as_the_file_writes_them() {
        for g in catalog() {
            for c in g.choices {
                let b: Binding = c.binding.parse().unwrap();
                assert_eq!(b.to_string(), c.binding);
                assert!(!c.label.is_empty(), "{}", c.binding);
            }
        }
    }

    #[test]
    fn labels_cover_every_binding_in_the_file() {
        let s = settings(with_code(), "all".into());
        assert_eq!(s.labels["key:Ctrl+Z"], "Undo");
        assert_eq!(s.labels["none"], "Do nothing");
        assert_eq!(s.labels["gestures"], "Gestures");
    }

    #[test]
    fn setting_and_clearing_in_an_app_profile() {
        let mut c = with_code();
        apply(
            &mut c,
            button("code", ButtonSlot::Forward, Some("key:Ctrl+Shift+Z")),
        )
        .unwrap();
        assert_eq!(
            c.button("code", ButtonSlot::Forward).unwrap().to_string(),
            "key:Ctrl+Shift+Z"
        );
        apply(&mut c, button("code", ButtonSlot::Back, None)).unwrap();
        // Back falls back to All apps.
        assert_eq!(
            c.button("code", ButtonSlot::Back).unwrap().to_string(),
            "click:back"
        );
        assert!(!c.profiles["code"].buttons.contains_key(&ButtonSlot::Back));
    }

    #[test]
    fn clearing_in_all_apps_puts_the_default_back() {
        let mut c = Config::default();
        apply(&mut c, button("all", ButtonSlot::Back, Some("media:mute"))).unwrap();
        apply(&mut c, button("all", ButtonSlot::Back, None)).unwrap();
        assert_eq!(c, Config::default());
    }

    #[test]
    fn refuses_what_the_service_cant_do() {
        let mut c = Config::default();
        assert!(apply(&mut c, button("all", ButtonSlot::Back, Some("hscroll"))).is_err());
        assert!(apply(&mut c, button("all", ButtonSlot::ThumbWheel, Some("key:A"))).is_err());
        assert!(apply(
            &mut c,
            button("all", ButtonSlot::Back, Some("key:Ctrl+Nope"))
        )
        .is_err());
        assert!(apply(&mut c, button("nope", ButtonSlot::Back, Some("key:A"))).is_err());
        let g = Edit::Gesture {
            profile: "all".into(),
            slot: GestureSlot::Up,
            binding: Some("gestures".into()),
        };
        assert!(apply(&mut c, g).is_err());
        assert_eq!(
            c,
            Config::default(),
            "a refused change leaves nothing behind"
        );
    }

    #[test]
    fn gestures_and_ring_slots() {
        let mut c = with_code();
        let g = Edit::Gesture {
            profile: "code".into(),
            slot: GestureSlot::Up,
            binding: Some("media:next".into()),
        };
        apply(&mut c, g).unwrap();
        assert_eq!(
            c.gesture("code", GestureSlot::Up).unwrap().to_string(),
            "media:next"
        );
        let r = Edit::Ring {
            profile: "all".into(),
            slot: RingSlot::Up,
            binding: Some("none".into()),
        };
        apply(&mut c, r).unwrap();
        assert_eq!(c.ring("all", RingSlot::Up).unwrap().to_string(), "none");
    }

    #[test]
    fn edits_read_from_the_window() {
        let e: Edit = serde_json::from_str(
            r#"{"kind":"button","profile":"all","slot":"haptic-panel","binding":"media:mute"}"#,
        )
        .unwrap();
        assert!(matches!(
            e,
            Edit::Button {
                slot: ButtonSlot::HapticPanel,
                ..
            }
        ));
    }

    #[test]
    fn settings_go_to_the_window_as_data() {
        let v = serde_json::to_value(settings(with_code(), "all".into())).unwrap();
        assert_eq!(
            v["config"]["profiles"]["code"]["buttons"]["back"],
            "key:Ctrl+Z"
        );
        assert_eq!(v["config"]["profiles"]["all"]["kind"], "all");
        assert_eq!(v["activeProfile"], "all");
    }

    fn setting(path: &str, value: serde_json::Value) -> Edit {
        Edit::Setting {
            path: path.into(),
            value,
        }
    }

    #[test]
    fn settings_change_one_value() {
        let mut c = Config::default();
        apply(&mut c, setting("haptics.events.ring.on", false.into())).unwrap();
        assert!(!c.haptics.events.ring.on);
        apply(&mut c, setting("pointer.dpi", 1600.into())).unwrap();
        assert_eq!(c.pointer.dpi, 1600);
        apply(
            &mut c,
            setting("haptics.events.gesture.pattern", "buzz".into()),
        )
        .unwrap();
        assert_eq!(
            c.haptics.events.gesture.pattern,
            heymouse_config::HapticPattern::Buzz
        );
    }

    #[test]
    fn settings_refuse_bad_paths_and_values() {
        let before = Config::default();
        let mut c = before.clone();
        for (path, value) in [
            ("profiles.all.name", serde_json::json!("x")),
            ("version", serde_json::json!(2)),
            ("pointer", serde_json::json!({})),
            ("haptics.events", serde_json::json!(1)),
            ("pointer.nope", serde_json::json!(1)),
            ("pointer.dpi", serde_json::json!("fast")),
            ("pointer.dpi", serde_json::json!(40000)),
            ("scroll.speed", serde_json::json!(0)),
            ("haptics.events.ring.pattern", serde_json::json!("loud")),
        ] {
            assert!(
                apply(&mut c, setting(path, value)).is_err(),
                "{path} was taken"
            );
            assert_eq!(c, before, "{path} changed the config");
        }
    }

    #[test]
    fn setting_edit_reads_from_json() {
        let e: Edit = serde_json::from_str(
            r#"{"kind":"setting","path":"thumb_wheel.inverted","value":true}"#,
        )
        .unwrap();
        let mut c = Config::default();
        apply(&mut c, e).unwrap();
        assert!(c.thumb_wheel.inverted);
    }

    fn add(name: &str, matches: &str) -> Edit {
        Edit::AddProfile {
            name: name.into(),
            matches: matches.into(),
        }
    }

    #[test]
    fn adding_a_profile_starts_from_all_apps_and_its_preset() {
        let mut c = Config::default();
        apply(&mut c, add("Files", "org.gnome.Nautilus")).unwrap();
        let files = &c.profiles["nautilus"];
        assert_eq!(files.name, "Files");
        assert_eq!(files.kind, ProfileKind::App);
        assert!(files.buttons.is_empty() && files.gestures.is_empty() && files.ring.is_empty());

        apply(&mut c, add("Firefox", "firefox")).unwrap();
        assert_eq!(
            c.gesture("firefox", GestureSlot::Right)
                .unwrap()
                .to_string(),
            "key:Ctrl+PageDown"
        );
        // Everything the preset leaves alone still comes from All apps.
        assert_eq!(
            c.button("firefox", ButtonSlot::Back).unwrap().to_string(),
            "click:back"
        );
    }

    #[test]
    fn an_app_gets_one_profile_and_a_free_id() {
        let mut c = with_code();
        let before = c.clone();
        let err = apply(&mut c, add("Code again", "Code.desktop")).unwrap_err();
        assert_eq!(err, "VS Code already has a profile");
        assert_eq!(c, before, "a refused change leaves nothing behind");

        apply(&mut c, add("Code OSS", "com.example.code")).unwrap();
        assert_eq!(c.profiles["code-2"].matches, "com.example.code");
        apply(&mut c, add("Other code", "org.other.Code-Insiders")).unwrap();
        assert!(c.profiles.contains_key("code-insiders"));
        apply(&mut c, add("All", "all")).unwrap();
        assert!(c.profiles.contains_key("app"));
    }

    #[test]
    fn bad_names_and_ids_are_refused() {
        let mut c = Config::default();
        assert!(apply(&mut c, add("", "firefox")).is_err());
        assert!(apply(&mut c, add("Firefox", "")).is_err());
        assert!(apply(&mut c, add("Firefox", "fire fox")).is_err());
        assert!(apply(&mut c, add("Fire\nfox", "firefox")).is_err());
        assert_eq!(c.profiles.len(), 1);
    }

    #[test]
    fn removing_a_profile_keeps_its_children_working() {
        let mut c = Config::from_toml(
            &(Config::default().to_toml()
                + r#"
[profiles.chrome]
name = "Chrome"
kind = "app"
match = "google-chrome"
gestures = { left = "key:Ctrl+PageUp" }

[profiles.github]
name = "GitHub"
kind = "site"
match = "github.com"
parent = "chrome"
"#),
        )
        .unwrap();
        apply(
            &mut c,
            Edit::RemoveProfile {
                profile: "chrome".into(),
            },
        )
        .unwrap();
        assert!(!c.profiles.contains_key("chrome"));
        assert_eq!(c.profiles["github"].parent, None);
        assert!(apply(
            &mut c,
            Edit::RemoveProfile {
                profile: "all".into()
            }
        )
        .is_err());
        assert!(apply(
            &mut c,
            Edit::RemoveProfile {
                profile: "nope".into()
            }
        )
        .is_err());
    }
}
