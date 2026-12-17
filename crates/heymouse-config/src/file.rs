//! Reading and writing the file.
//!
//! Writes go to a temporary file in the same folder, which is then renamed
//! over the old one, so a crash mid-write never leaves half a file.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::binding::Binding;
use crate::profiles::{GestureSlot, ProfileError};
use crate::schema::{Config, ALL_APPS, CURRENT_VERSION};

const HEADER: &str = "\
# HeyMouse settings. The HeyMouse app changes this file for you. If you
# edit it by hand, HeyMouse picks the change up within a few seconds.
";

#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    /// Not valid TOML, or a value of the wrong kind.
    Parse(toml::de::Error),
    /// Written by a newer HeyMouse. It is left alone, never overwritten.
    TooNew(u32),
    /// Parsed, but a value is out of range.
    Invalid(String),
    Profiles(ProfileError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io(e) => write!(f, "could not read the settings file: {e}"),
            LoadError::Parse(e) => write!(f, "the settings file has a mistake: {e}"),
            LoadError::TooNew(v) => write!(
                f,
                "the settings file is from a newer HeyMouse (version {v}); update HeyMouse to use it"
            ),
            LoadError::Invalid(why) => write!(f, "the settings file has a value out of range: {why}"),
            LoadError::Profiles(e) => write!(f, "the settings file's profiles don't fit together: {e}"),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<io::Error> for LoadError {
    fn from(e: io::Error) -> Self {
        LoadError::Io(e)
    }
}

/// `$XDG_CONFIG_HOME/heymouse/config.toml`, or `~/.config/...` when that
/// isn't set. `None` when neither variable is set.
pub fn default_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".config"))
        })?;
    Some(base.join("heymouse").join("config.toml"))
}

impl Config {
    /// Parses a file's text and checks it.
    pub fn from_toml(text: &str) -> Result<Config, LoadError> {
        // Read the version on its own first, so a newer file whose other
        // keys this version doesn't understand still gets the right error.
        #[derive(serde::Deserialize)]
        struct VersionOnly {
            version: Option<u32>,
        }
        let v: VersionOnly = toml::from_str(text).map_err(LoadError::Parse)?;
        match v.version {
            Some(v) if v > CURRENT_VERSION => return Err(LoadError::TooNew(v)),
            Some(0) => return Err(LoadError::Invalid("version 0".into())),
            _ => {}
        }
        let mut config: Config = toml::from_str(text).map_err(LoadError::Parse)?;
        if v.version.unwrap_or(1) < 2 {
            config.gestures_to_overview();
        }
        config.version = CURRENT_VERSION;
        config.validate()?;
        Ok(config)
    }

    /// Version 2: gesture up and down on All apps open and close the window
    /// overview. A slot still set to what version 1 put there (show apps,
    /// show desktop) moves to the new default; one the user changed stays.
    fn gestures_to_overview(&mut self) {
        let Some(all) = self.profiles.get_mut(ALL_APPS) else {
            return;
        };
        for (slot, old, new) in [
            (GestureSlot::Up, "key:Super+A", "overview:show"),
            (GestureSlot::Down, "key:Super+D", "overview:hide"),
        ] {
            let old: Binding = old.parse().expect("a known binding");
            if all.gestures.get(&slot) == Some(&old) {
                all.gestures
                    .insert(slot, new.parse().expect("a known binding"));
            }
        }
    }

    /// The file's text.
    pub fn to_toml(&self) -> String {
        let body = toml::to_string(self).unwrap_or_else(|e| {
            // Every type in the schema serializes to TOML; this would be a
            // bug in HeyMouse, not in the user's settings.
            panic!("settings didn't serialize: {e}")
        });
        format!("{HEADER}\n{body}")
    }

    /// Checks every range. Profiles are checked too, and All apps is put
    /// back if it was missing.
    pub fn validate(&mut self) -> Result<(), LoadError> {
        let check = |ok: bool, what: &str| {
            if ok {
                Ok(())
            } else {
                Err(LoadError::Invalid(what.to_string()))
            }
        };
        check(
            (50..=32_000).contains(&self.pointer.dpi),
            "pointer.dpi is 50 to 32000",
        )?;
        check(
            (1..=50).contains(&self.scroll.smartshift_threshold),
            "scroll.smartshift_threshold is 1 to 50",
        )?;
        check(
            (1..=100).contains(&self.scroll.speed),
            "scroll.speed is 1 to 100",
        )?;
        check(
            (1..=100).contains(&self.thumb_wheel.speed),
            "thumb_wheel.speed is 1 to 100",
        )?;
        self.check_profiles().map_err(LoadError::Profiles)
    }
}

/// Reads and checks the file at `path`.
pub fn load(path: &Path) -> Result<Config, LoadError> {
    let text = fs::read_to_string(path)?;
    Config::from_toml(&text)
}

/// Like [`load`], but a missing file gives the defaults.
pub fn load_or_default(path: &Path) -> Result<Config, LoadError> {
    match fs::read_to_string(path) {
        Ok(text) => Config::from_toml(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(LoadError::Io(e)),
    }
}

/// Checks `config` and writes it to `path`, creating the folder if needed.
/// Refuses to replace a file from a newer HeyMouse.
pub fn save(path: &Path, config: &Config) -> Result<(), LoadError> {
    let mut config = config.clone();
    config.version = CURRENT_VERSION;
    config.validate()?;
    if let Ok(existing) = fs::read_to_string(path) {
        if let Err(LoadError::TooNew(v)) = Config::from_toml(&existing) {
            return Err(LoadError::TooNew(v));
        }
    }
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no folder in the path"))?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(".config.toml.tmp");
    {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(config.to_toml().as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{HapticStrength, ScrollMode};

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "heymouse-config-test-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn defaults_match_the_design() {
        let c = Config::default();
        assert_eq!(c.pointer.dpi, 1600);
        assert_eq!(c.scroll.mode, ScrollMode::SmartShift);
        assert_eq!(c.haptics.strength, HapticStrength::Medium);
        assert_eq!(c.version, CURRENT_VERSION);
    }

    #[test]
    fn empty_and_partial_files_take_defaults() {
        assert_eq!(Config::from_toml("").unwrap(), Config::default());
        let c = Config::from_toml("version = 1\n[pointer]\ndpi = 3200\n").unwrap();
        assert_eq!(c.pointer.dpi, 3200);
        assert!(!c.pointer.acceleration);
        assert_eq!(c.scroll, Config::default().scroll);
    }

    #[test]
    fn version_1_gestures_move_to_the_overview() {
        let mut old = Config::default();
        let all = old.profiles.get_mut(ALL_APPS).unwrap();
        all.gestures
            .insert(GestureSlot::Up, "key:Super+A".parse().unwrap());
        all.gestures
            .insert(GestureSlot::Down, "key:Super+D".parse().unwrap());
        old.version = 1;
        let c = Config::from_toml(&old.to_toml().replace("version = 2", "version = 1")).unwrap();
        let g = &c.profiles[ALL_APPS].gestures;
        assert_eq!(g[&GestureSlot::Up].to_string(), "overview:show");
        assert_eq!(g[&GestureSlot::Down].to_string(), "overview:hide");
        assert_eq!(c.version, CURRENT_VERSION);

        // A gesture the user picked stays, in version 1 and after.
        let all = old.profiles.get_mut(ALL_APPS).unwrap();
        all.gestures
            .insert(GestureSlot::Up, "key:Ctrl+C".parse().unwrap());
        let text = old.to_toml();
        let c = Config::from_toml(&text.replace("version = 2", "version = 1")).unwrap();
        let g = &c.profiles[ALL_APPS].gestures;
        assert_eq!(g[&GestureSlot::Up].to_string(), "key:Ctrl+C");
        assert_eq!(g[&GestureSlot::Down].to_string(), "overview:hide");
        let c = Config::from_toml(&text.replace("version = 1", "version = 2")).unwrap();
        assert_eq!(
            c.profiles[ALL_APPS].gestures[&GestureSlot::Down].to_string(),
            "key:Super+D"
        );
    }

    #[test]
    fn round_trips() {
        let mut c = Config::default();
        c.scroll.natural = true;
        c.haptics.strength = HapticStrength::Strong;
        let text = c.to_toml();
        assert!(text.starts_with("# HeyMouse settings"));
        assert_eq!(Config::from_toml(&text).unwrap(), c);
    }

    #[test]
    fn writes_readable_toml() {
        let text = Config::default().to_toml();
        assert!(text.contains("version = 2"));
        assert!(text.contains("mode = \"smartshift\""));
        assert!(text.contains("haptic-panel = \"ring\""));
        assert!(text.contains("up-right = \"key:Print\""));
    }

    #[test]
    fn newer_file_is_refused_and_kept() {
        let dir = temp_dir("newer");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let newer = "version = 7\nshiny_new_thing = true\n";
        fs::write(&path, newer).unwrap();
        assert!(matches!(load(&path), Err(LoadError::TooNew(7))));
        assert!(matches!(
            save(&path, &Config::default()),
            Err(LoadError::TooNew(7))
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), newer);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn out_of_range_and_bad_bindings_are_refused() {
        assert!(matches!(
            Config::from_toml("[pointer]\ndpi = 10\n"),
            Err(LoadError::Invalid(_))
        ));
        assert!(matches!(
            Config::from_toml("[scroll]\nsmartshift_threshold = 0\n"),
            Err(LoadError::Invalid(_))
        ));
        assert!(matches!(
            Config::from_toml("[profiles.all]\nname = \"All apps\"\nkind = \"all\"\n[profiles.all.buttons]\nright = \"key:Nope\"\n"),
            Err(LoadError::Parse(_))
        ));
        // Left click isn't a slot, so it can't be remapped from the file.
        assert!(matches!(
            Config::from_toml("[profiles.all]\nname = \"All apps\"\nkind = \"all\"\n[profiles.all.buttons]\nleft = \"none\"\n"),
            Err(LoadError::Parse(_))
        ));
    }

    #[test]
    fn save_then_load() {
        let dir = temp_dir("save");
        let path = dir.join("nested").join("config.toml");
        let mut c = Config::default();
        c.pointer.dpi = 1200;
        save(&path, &c).unwrap();
        assert_eq!(load(&path).unwrap(), c);
        assert!(!dir.join("nested").join(".config.toml.tmp").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        assert_eq!(
            load_or_default(&dir.join("missing.toml")).unwrap(),
            Config::default()
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
