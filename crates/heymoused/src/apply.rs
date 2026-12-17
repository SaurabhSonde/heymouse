//! Sending the user's settings to a mouse.
//!
//! The mouse forgets some settings when it sleeps, switches computer or
//! reconnects, and another app may have changed others, so the service
//! sends them all again each time the mouse comes back. Each setting is
//! sent on its own: one the mouse doesn't have is skipped, and one that
//! fails doesn't stop the rest.

use std::fmt;
use std::num::NonZeroU8;

use heymouse_config::{Config, HapticStrength as CfgStrength, ScrollMode};
use hidpp::features::haptics::HapticStrength;
use hidpp::features::smartshift::{SmartShiftChange, WheelMode, ALWAYS_RATCHET};
use hidpp::{Device, Error, Transport};

/// What happened to one setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Sent. The text says what was sent.
    Set(String),
    /// The mouse doesn't have this setting.
    NotOnMouse,
    /// Sending failed; the other settings were still sent.
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub setting: &'static str,
    pub outcome: Outcome,
}

impl fmt::Display for Applied {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.outcome {
            Outcome::Set(what) => write!(f, "{:<14} {what}", self.setting),
            Outcome::NotOnMouse => write!(f, "{:<14} not on this mouse", self.setting),
            Outcome::Failed(why) => write!(f, "{:<14} failed: {why}", self.setting),
        }
    }
}

fn outcome(result: Result<String, Error>) -> Outcome {
    match result {
        Ok(what) => Outcome::Set(what),
        Err(Error::FeatureNotSupported(_)) => Outcome::NotOnMouse,
        Err(e) => Outcome::Failed(e.to_string()),
    }
}

/// The SmartShift change for the scroll settings.
pub fn smartshift_change(cfg: &Config) -> SmartShiftChange {
    match cfg.scroll.mode {
        ScrollMode::SmartShift => SmartShiftChange {
            mode: Some(WheelMode::Ratchet),
            // The file allows 1 to 50, so this is never zero.
            auto_disengage: NonZeroU8::new(cfg.scroll.smartshift_threshold.max(1)),
            torque: None,
        },
        ScrollMode::Ratchet => SmartShiftChange {
            mode: Some(WheelMode::Ratchet),
            auto_disengage: NonZeroU8::new(ALWAYS_RATCHET),
            torque: None,
        },
        ScrollMode::Free => SmartShiftChange {
            mode: Some(WheelMode::FreeSpin),
            auto_disengage: None,
            torque: None,
        },
    }
}

fn strength(s: CfgStrength) -> HapticStrength {
    match s {
        CfgStrength::Off => HapticStrength::Off,
        CfgStrength::Subtle => HapticStrength::Subtle,
        CfgStrength::Medium => HapticStrength::Medium,
        CfgStrength::Strong => HapticStrength::Strong,
    }
}

/// Sends every device setting in `cfg` to `dev`.
pub fn apply<T: Transport>(dev: &mut Device<T>, cfg: &Config) -> Vec<Applied> {
    let mut done = Vec::new();
    let mut step = |setting, result| {
        done.push(Applied {
            setting,
            outcome: outcome(result),
        })
    };

    // Pointer speed: the nearest value the mouse offers.
    let want = cfg.pointer.dpi;
    let dpi = dev.dpi_list(0).and_then(|list| {
        let dpi = list.nearest(want);
        dev.set_dpi(0, dpi)?;
        Ok(if dpi == want {
            format!("{dpi} DPI")
        } else {
            format!("{dpi} DPI (nearest to {want})")
        })
    });
    step("pointer speed", dpi);

    let change = smartshift_change(cfg);
    let scroll = dev.set_smartshift(change).map(|()| match cfg.scroll.mode {
        ScrollMode::SmartShift => {
            format!("SmartShift at {}", cfg.scroll.smartshift_threshold)
        }
        ScrollMode::Ratchet => "ratchet".into(),
        ScrollMode::Free => "free spin".into(),
    });
    step("scroll mode", scroll);

    let natural = cfg.scroll.natural;
    step(
        "natural scroll",
        dev.set_wheel_inverted(natural)
            .map(|()| if natural { "on" } else { "off" }.to_string()),
    );

    let inverted = cfg.thumb_wheel.inverted;
    step(
        "thumb wheel",
        dev.thumb_wheel_status()
            // Leave whether HeyMouse handles the thumb wheel as it is; only
            // the direction comes from the file.
            .and_then(|s| dev.set_thumb_wheel(s.diverted, inverted))
            .map(|()| if inverted { "inverted" } else { "normal" }.to_string()),
    );

    let s = cfg.haptics.strength;
    step(
        "haptics",
        dev.set_haptic_strength(strength(s))
            .map(|()| format!("{s:?}").to_lowercase()),
    );

    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use hidpp::MockTransport;

    /// Answers root getFeature for `id` with `index` (0 = not on the mouse),
    /// using software id `sw`.
    fn feature(mock: MockTransport, sw: u8, id: u16, index: u8) -> MockTransport {
        let [hi, lo] = id.to_be_bytes();
        mock.expect(
            &[0x10, 0xFF, 0x00, sw, hi, lo],
            &[&[0x11, 0xFF, 0x00, sw, index, 0x00, 0x00]],
        )
    }

    #[test]
    fn smartshift_modes() {
        let mut cfg = Config::default();
        let c = smartshift_change(&cfg);
        assert_eq!(c.mode, Some(WheelMode::Ratchet));
        assert_eq!(c.auto_disengage.map(NonZeroU8::get), Some(12));
        cfg.scroll.mode = ScrollMode::Ratchet;
        assert_eq!(
            smartshift_change(&cfg).auto_disengage.map(NonZeroU8::get),
            Some(ALWAYS_RATCHET)
        );
        cfg.scroll.mode = ScrollMode::Free;
        assert_eq!(smartshift_change(&cfg).mode, Some(WheelMode::FreeSpin));
        assert_eq!(smartshift_change(&cfg).auto_disengage, None);
    }

    /// A mouse with only Adjustable DPI: the rest is skipped, and the DPI
    /// is moved to the nearest value the mouse lists.
    #[test]
    fn sends_what_the_mouse_has_and_skips_the_rest() {
        let mut mock = feature(MockTransport::new(), 0x01, 0x2201, 0x09)
            // getSensorDpiList(0): 400 to 4000 in steps of 100.
            .expect(
                &[0x10, 0xFF, 0x09, 0x12, 0x00],
                &[&[
                    0x11, 0xFF, 0x09, 0x12, 0x00, 0x01, 0x90, 0xE0, 0x64, 0x0F, 0xA0, 0x00, 0x00,
                ]],
            )
            // set_dpi checks the list again, then sends 1600.
            .expect(
                &[0x10, 0xFF, 0x09, 0x13, 0x00],
                &[&[
                    0x11, 0xFF, 0x09, 0x13, 0x00, 0x01, 0x90, 0xE0, 0x64, 0x0F, 0xA0, 0x00, 0x00,
                ]],
            )
            .expect(
                &[0x10, 0xFF, 0x09, 0x34, 0x00, 0x06, 0x40],
                &[&[0x11, 0xFF, 0x09, 0x34, 0x00, 0x06, 0x40]],
            );
        mock = feature(mock, 0x05, 0x2111, 0);
        mock = feature(mock, 0x06, 0x2110, 0);
        mock = feature(mock, 0x07, 0x2121, 0);
        mock = feature(mock, 0x08, 0x2150, 0);
        mock = feature(mock, 0x09, 0x19B0, 0);

        let mut dev = Device::new(&mut mock, 0xFF);
        let done = apply(&mut dev, &Config::default());
        drop(dev);
        assert!(mock.is_done(), "{:?}", mock.written());
        assert_eq!(done[0].outcome, Outcome::Set("1600 DPI".into()));
        for a in &done[1..] {
            assert_eq!(a.outcome, Outcome::NotOnMouse, "{a}");
        }
    }
}
