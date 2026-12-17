//! Haptic feedback (`0x19B0`), the small motor in the MX Master 4's thumb
//! rest.
//!
//! Logitech hasn't published this feature. The layout below was read from
//! two independent open-source implementations (Solaar and the
//! `openlogi-hidpp` crate, which says it was checked on an MX Master 4);
//! both agree on every function HeyMouse uses. Because it is reverse
//! engineered, HeyMouse only changes anything on feature versions listed in
//! [`VERIFIED_VERSIONS`], and only plays waveforms the mouse says it has.
//!
//! | Function | Name | Params | Reply |
//! | --- | --- | --- | --- |
//! | 0 | getCapabilities | | 4 bytes not yet understood, waveform mask (u32, big-endian) |
//! | 1 | getConfiguration | | enabled (bit 0), intensity 0 to 100, level info |
//! | 2 | setConfiguration | enabled, intensity, 0 | |
//! | 4 | playWaveform | waveform id | |
//!
//! Bit `n` of the waveform mask means waveform `n` can be played. The third
//! byte of getConfiguration describes the mouse's intensity steps; the two
//! sources read it differently, so HeyMouse keeps it raw and only ever sends
//! intensities 0 to 100.

use crate::device::{Device, FeatureInfo};
use crate::error::{Error, Result};
use crate::feature_ids::HAPTIC;
use crate::transport::Transport;

/// Feature versions whose layout matches the table above. A mouse with
/// another version can still be read, but nothing is changed or played.
pub const VERIFIED_VERSIONS: &[u8] = &[0];

/// The built-in waveforms, by the ids the mouse uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Waveform {
    SharpStateChange,
    DampStateChange,
    SharpCollision,
    DampCollision,
    SubtleCollision,
    HappyAlert,
    AngryAlert,
    Completed,
    Square,
    Wave,
    Firework,
    Mad,
    Knock,
    Jingle,
    Ringing,
    WhisperCollision,
}

impl Waveform {
    const ALL: [(Waveform, u8, &'static str); 16] = [
        (Waveform::SharpStateChange, 0x00, "sharp-state-change"),
        (Waveform::DampStateChange, 0x01, "damp-state-change"),
        (Waveform::SharpCollision, 0x02, "sharp-collision"),
        (Waveform::DampCollision, 0x03, "damp-collision"),
        (Waveform::SubtleCollision, 0x04, "subtle-collision"),
        (Waveform::HappyAlert, 0x05, "happy-alert"),
        (Waveform::AngryAlert, 0x06, "angry-alert"),
        (Waveform::Completed, 0x07, "completed"),
        (Waveform::Square, 0x08, "square"),
        (Waveform::Wave, 0x09, "wave"),
        (Waveform::Firework, 0x0A, "firework"),
        (Waveform::Mad, 0x0B, "mad"),
        (Waveform::Knock, 0x0C, "knock"),
        (Waveform::Jingle, 0x0D, "jingle"),
        (Waveform::Ringing, 0x0E, "ringing"),
        (Waveform::WhisperCollision, 0x1B, "whisper-collision"),
    ];

    /// Every known waveform.
    pub fn all() -> impl Iterator<Item = Waveform> {
        Self::ALL.iter().map(|(w, _, _)| *w)
    }

    /// The id sent to the mouse.
    pub fn id(self) -> u8 {
        Self::ALL
            .iter()
            .find(|(w, _, _)| *w == self)
            .map_or(0, |e| e.1)
    }

    /// A short lowercase name, for the CLI and config files.
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(w, _, _)| *w == self)
            .map_or("", |e| e.2)
    }

    pub fn from_name(name: &str) -> Option<Waveform> {
        Self::ALL
            .iter()
            .find(|(_, _, n)| n.eq_ignore_ascii_case(name))
            .map(|(w, _, _)| *w)
    }
}

/// What the mouse says it can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HapticCapabilities {
    /// Bit `n` set: waveform `n` can be played.
    pub waveform_mask: u32,
}

impl HapticCapabilities {
    pub fn supports(self, w: Waveform) -> bool {
        // Ids are all below 32, so the shift can't overflow.
        self.waveform_mask & (1u32 << w.id()) != 0
    }

    pub fn waveforms(self) -> impl Iterator<Item = Waveform> {
        Waveform::all().filter(move |w| self.supports(*w))
    }
}

/// The haptics setting now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HapticConfig {
    pub enabled: bool,
    /// 0 to 100.
    pub intensity: u8,
    /// The mouse's description of its intensity steps, kept as sent.
    pub level_info: u8,
}

/// The four choices in the HeyMouse app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HapticStrength {
    Off,
    Subtle,
    Medium,
    Strong,
}

impl HapticStrength {
    /// The intensity sent for each choice. These match the levels Solaar
    /// offers, so they are known to be accepted.
    pub fn intensity(self) -> Option<u8> {
        match self {
            HapticStrength::Off => None,
            HapticStrength::Subtle => Some(25),
            HapticStrength::Medium => Some(50),
            HapticStrength::Strong => Some(100),
        }
    }

    /// The nearest choice to what the mouse reports.
    pub fn from_config(c: HapticConfig) -> HapticStrength {
        match (c.enabled, c.intensity) {
            (false, _) | (true, 0) => HapticStrength::Off,
            (true, 1..=37) => HapticStrength::Subtle,
            (true, 38..=75) => HapticStrength::Medium,
            (true, _) => HapticStrength::Strong,
        }
    }
}

/// What playing a waveform needs, read once while the mouse stays
/// connected, so each tick after that is a single request. The action ring
/// ticks as the pointer crosses into each slot, and three requests per tick
/// would lag behind a quick flick over Bluetooth.
///
/// Only made on a [verified version](VERIFIED_VERSIONS). Throw it away
/// when the mouse sleeps or reconnects: a new connection may number its
/// features differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HapticPlayer {
    feature: FeatureInfo,
    capabilities: HapticCapabilities,
}

impl HapticPlayer {
    pub fn capabilities(&self) -> HapticCapabilities {
        self.capabilities
    }
}

impl<T: Transport> Device<T> {
    /// Reads what [`play_haptic_with`](Self::play_haptic_with) needs.
    /// Refused on versions not yet checked.
    pub fn haptic_player(&mut self) -> Result<HapticPlayer> {
        self.check_haptics_version()?;
        let capabilities = self.haptic_capabilities()?;
        let feature = self
            .feature(HAPTIC)?
            .ok_or(Error::FeatureNotSupported(HAPTIC))?;
        Ok(HapticPlayer {
            feature,
            capabilities,
        })
    }

    /// Plays a waveform with what `player` read earlier: one request.
    /// Refused, without sending anything, if the mouse didn't list it.
    pub fn play_haptic_with(&mut self, player: &HapticPlayer, waveform: Waveform) -> Result<()> {
        if !player.capabilities.supports(waveform) {
            return Err(Error::Refused("this mouse doesn't have that waveform"));
        }
        // Lets `call` find the feature without asking the mouse again.
        self.remember(player.feature);
        self.call(HAPTIC, 4, &[waveform.id()])?;
        Ok(())
    }
}

impl<T: Transport> Device<T> {
    /// The haptics feature's version, or `FeatureNotSupported`.
    fn haptics_version(&mut self) -> Result<u8> {
        match self.feature(HAPTIC)? {
            Some(info) => Ok(info.version),
            None => Err(Error::FeatureNotSupported(HAPTIC)),
        }
    }

    /// Refuses, without sending anything, on versions not yet checked.
    fn check_haptics_version(&mut self) -> Result<()> {
        if VERIFIED_VERSIONS.contains(&self.haptics_version()?) {
            Ok(())
        } else {
            Err(Error::Refused(
                "this mouse's haptics version hasn't been checked yet",
            ))
        }
    }

    /// Which waveforms the mouse can play. Read only.
    pub fn haptic_capabilities(&mut self) -> Result<HapticCapabilities> {
        self.haptics_version()?;
        let reply = self.call(HAPTIC, 0, &[])?;
        let p = reply.params();
        let mask = p
            .get(4..8)
            .ok_or(Error::UnexpectedReply("haptic capabilities too short"))?;
        Ok(HapticCapabilities {
            waveform_mask: u32::from_be_bytes([mask[0], mask[1], mask[2], mask[3]]),
        })
    }

    /// Whether haptics are on, and how strong. Read only.
    pub fn haptic_config(&mut self) -> Result<HapticConfig> {
        self.haptics_version()?;
        let reply = self.call(HAPTIC, 1, &[])?;
        let p = reply.params();
        let intensity = p[1];
        if intensity > 100 {
            return Err(Error::UnexpectedReply("haptic intensity above 100"));
        }
        Ok(HapticConfig {
            enabled: p[0] & 0x01 != 0,
            intensity,
            level_info: p[2],
        })
    }

    /// Turns haptics on at `intensity` (1 to 100), or off with `None`.
    /// Turning off keeps the current intensity, so turning on again later
    /// without a value would feel the same as before.
    pub fn set_haptics(&mut self, intensity: Option<u8>) -> Result<()> {
        if let Some(i) = intensity {
            if !(1..=100).contains(&i) {
                return Err(Error::Refused("haptic intensity is 1 to 100"));
            }
        }
        self.check_haptics_version()?;
        let (enabled, value) = match intensity {
            Some(i) => (1, i),
            None => (0, self.haptic_config()?.intensity),
        };
        self.call(HAPTIC, 2, &[enabled, value, 0])?;
        Ok(())
    }

    /// Sets one of the app's four choices.
    pub fn set_haptic_strength(&mut self, strength: HapticStrength) -> Result<()> {
        self.set_haptics(strength.intensity())
    }

    /// Plays a waveform now. Refused, without sending anything, if the mouse
    /// doesn't list it.
    pub fn play_haptic(&mut self, waveform: Waveform) -> Result<()> {
        self.check_haptics_version()?;
        if !self.haptic_capabilities()?.supports(waveform) {
            return Err(Error::Refused("this mouse doesn't have that waveform"));
        }
        self.call(HAPTIC, 4, &[waveform.id()])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::MockTransport;

    /// Root getFeature(0x19B0), answered with index 0x0C and `version`.
    fn found(version: u8) -> MockTransport {
        MockTransport::new().expect(
            &[0x10, 0xFF, 0x00, 0x01, 0x19, 0xB0],
            &[&[0x11, 0xFF, 0x00, 0x01, 0x0C, 0x00, version]],
        )
    }

    /// getCapabilities reply for software id `sw`: waveforms 1 and 4 only.
    fn caps(sw: u8) -> [u8; 12] {
        [0x11, 0xFF, 0x0C, sw, 0, 0, 0, 0, 0x00, 0x00, 0x00, 0x12]
    }

    #[test]
    fn waveform_ids_and_names_round_trip() {
        for w in Waveform::all() {
            assert_eq!(Waveform::from_name(w.name()), Some(w));
            assert!(w.id() < 32);
        }
        assert_eq!(Waveform::WhisperCollision.id(), 0x1B);
        assert_eq!(Waveform::from_name("nope"), None);
    }

    #[test]
    fn reads_capabilities_and_config() {
        let mut mock = found(0)
            .expect(&[0x10, 0xFF, 0x0C, 0x02], &[&caps(0x02)])
            .expect(
                &[0x10, 0xFF, 0x0C, 0x13],
                &[&[0x11, 0xFF, 0x0C, 0x13, 0x01, 0x32, 0x01]],
            );
        let mut dev = Device::new(&mut mock, 0xFF);
        let caps = dev.haptic_capabilities().unwrap();
        assert_eq!(
            caps.waveforms().collect::<Vec<_>>(),
            vec![Waveform::DampStateChange, Waveform::SubtleCollision]
        );
        let cfg = dev.haptic_config().unwrap();
        assert_eq!(
            cfg,
            HapticConfig {
                enabled: true,
                intensity: 50,
                level_info: 1
            }
        );
        assert_eq!(HapticStrength::from_config(cfg), HapticStrength::Medium);
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn sets_strength_and_off_keeps_intensity() {
        let mut mock = found(0)
            .expect(
                &[0x10, 0xFF, 0x0C, 0x22, 0x01, 0x19, 0x00],
                &[&[0x11, 0xFF, 0x0C, 0x22]],
            )
            .expect(
                &[0x10, 0xFF, 0x0C, 0x13],
                &[&[0x11, 0xFF, 0x0C, 0x13, 0x01, 0x19, 0x01]],
            )
            .expect(
                &[0x10, 0xFF, 0x0C, 0x24, 0x00, 0x19, 0x00],
                &[&[0x11, 0xFF, 0x0C, 0x24]],
            );
        let mut dev = Device::new(&mut mock, 0xFF);
        dev.set_haptic_strength(HapticStrength::Subtle).unwrap();
        dev.set_haptic_strength(HapticStrength::Off).unwrap();
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn plays_only_listed_waveforms() {
        let mut mock = found(0)
            .expect(&[0x10, 0xFF, 0x0C, 0x02], &[&caps(0x02)])
            .expect(
                &[0x10, 0xFF, 0x0C, 0x43, 0x04],
                &[&[0x11, 0xFF, 0x0C, 0x43]],
            )
            .expect(&[0x10, 0xFF, 0x0C, 0x04], &[&caps(0x04)]);
        let mut dev = Device::new(&mut mock, 0xFF);
        dev.play_haptic(Waveform::SubtleCollision).unwrap();
        assert!(matches!(
            dev.play_haptic(Waveform::Firework),
            Err(Error::Refused(_))
        ));
        drop(dev);
        assert!(mock.is_done());
        // The refused waveform was never sent.
        assert!(!mock
            .written()
            .iter()
            .any(|w| w.get(3).is_some_and(|f| f >> 4 == 4) && w.get(4) == Some(&0x0A)));
    }

    #[test]
    fn unknown_version_is_read_only() {
        let mut mock = found(3).expect(
            &[0x10, 0xFF, 0x0C, 0x12],
            &[&[0x11, 0xFF, 0x0C, 0x12, 0x01, 0x32, 0x01]],
        );
        let mut dev = Device::new(&mut mock, 0xFF);
        assert!(dev.haptic_config().is_ok());
        assert!(matches!(
            dev.set_haptic_strength(HapticStrength::Strong),
            Err(Error::Refused(_))
        ));
        assert!(matches!(
            dev.play_haptic(Waveform::DampStateChange),
            Err(Error::Refused(_))
        ));
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn bad_intensity_is_refused_before_anything_is_sent() {
        let mut mock = MockTransport::new();
        let mut dev = Device::new(&mut mock, 0xFF);
        assert!(matches!(dev.set_haptics(Some(0)), Err(Error::Refused(_))));
        assert!(matches!(dev.set_haptics(Some(101)), Err(Error::Refused(_))));
        drop(dev);
        assert!(mock.written().is_empty());
    }

    #[test]
    fn missing_feature_says_so() {
        let mut mock = MockTransport::new().expect(
            &[0x10, 0xFF, 0x00, 0x01, 0x19, 0xB0],
            &[&[0x11, 0xFF, 0x00, 0x01, 0x00, 0x00, 0x00]],
        );
        let mut dev = Device::new(&mut mock, 0xFF);
        assert!(matches!(
            dev.haptic_config(),
            Err(Error::FeatureNotSupported(0x19B0))
        ));
        // Asked once; the second call uses the remembered answer.
        assert!(matches!(
            dev.play_haptic(Waveform::Knock),
            Err(Error::FeatureNotSupported(0x19B0))
        ));
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn a_player_plays_with_one_request_each() {
        let mut mock = found(0)
            .expect(&[0x10, 0xFF, 0x0C, 0x02], &[&caps(0x02)])
            .expect(
                &[0x10, 0xFF, 0x0C, 0x43, 0x04],
                &[&[0x11, 0xFF, 0x0C, 0x43]],
            )
            .expect(
                &[0x10, 0xFF, 0x0C, 0x41, 0x01],
                &[&[0x11, 0xFF, 0x0C, 0x41]],
            );
        let mut dev = Device::new(&mut mock, 0xFF);
        let player = dev.haptic_player().unwrap();
        assert!(player.capabilities().supports(Waveform::SubtleCollision));
        dev.play_haptic_with(&player, Waveform::SubtleCollision)
            .unwrap();
        assert!(matches!(
            dev.play_haptic_with(&player, Waveform::Firework),
            Err(Error::Refused(_))
        ));
        drop(dev);
        // A fresh Device, as the service makes for each report: still one
        // request, no feature lookup.
        let mut dev = Device::new(&mut mock, 0xFF);
        dev.play_haptic_with(&player, Waveform::DampStateChange)
            .unwrap();
        drop(dev);
        assert!(mock.is_done());
    }

    #[test]
    fn no_player_on_an_unchecked_version() {
        let mut mock = found(3);
        let mut dev = Device::new(&mut mock, 0xFF);
        assert!(matches!(dev.haptic_player(), Err(Error::Refused(_))));
        drop(dev);
        assert!(mock.is_done());
    }
}
