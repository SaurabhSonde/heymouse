//! `heymouse-cli settings` and `heymouse-cli set`: read and change pointer
//! speed (DPI), SmartShift, wheel direction and haptics on the first mouse
//! found. `heymouse-cli haptic-play` plays one built-in waveform.
//!
//! Every change goes through the `hidpp` crate's checks, which refuse a
//! value the mouse doesn't list before anything is sent.

use std::num::NonZeroU8;
use std::process::ExitCode;

use hidpp::discovery;
use hidpp::features::haptics::{HapticStrength, Waveform};
use hidpp::features::smartshift::{SmartShiftChange, WheelMode, ALWAYS_RATCHET};
use hidpp::hidraw::Hidraw;
use hidpp::probe::probe_slot;
use hidpp::{Device, Error};

type Dev<'a> = Device<&'a mut Hidraw>;

/// Runs `f` on the first mouse found.
fn with_first_mouse(f: impl FnOnce(&mut Dev<'_>) -> ExitCode) -> ExitCode {
    let nodes = match discovery::scan() {
        Ok(n) => n,
        Err(e) => {
            eprintln!("could not read /sys/class/hidraw: {e}");
            return ExitCode::FAILURE;
        }
    };
    for node in &nodes {
        let Ok(mut hidraw) = Hidraw::open(&node.dev_path) else {
            continue;
        };
        for index in node.device_indexes() {
            let Ok(Some(summary)) = probe_slot(&mut hidraw, index, node.long_only()) else {
                continue;
            };
            if !summary.kind.is_some_and(|k| k.is_pointer()) {
                continue;
            }
            println!("{}", summary.name.as_deref().unwrap_or("Mouse"));
            let mut dev = Device::new(&mut hidraw, index).with_long_only(node.long_only());
            return f(&mut dev);
        }
    }
    println!("No mouse found. Run `heymouse-cli list` to check.");
    ExitCode::FAILURE
}

/// Prints a line for a setting, or why it isn't there.
fn show<V>(label: &str, value: Result<V, Error>, fmt: impl FnOnce(V) -> String) {
    match value {
        Ok(v) => println!("  {label:<14} {}", fmt(v)),
        Err(Error::FeatureNotSupported(_)) => println!("  {label:<14} not on this mouse"),
        Err(e) => println!("  {label:<14} could not read: {e}"),
    }
}

fn on_off(b: bool) -> &'static str {
    if b {
        "on"
    } else {
        "off"
    }
}

/// `heymouse-cli settings`. Read only.
pub fn show_all() -> ExitCode {
    with_first_mouse(|dev| {
        show("Pointer speed", dev.dpi(0), |d| match d.default {
            Some(def) => format!("{} DPI (mouse default {def})", d.dpi),
            None => format!("{} DPI", d.dpi),
        });
        show("DPI choices", dev.dpi_list(0), |l| {
            l.ranges
                .iter()
                .map(|r| {
                    if r.step == 0 {
                        r.min.to_string()
                    } else {
                        format!("{} to {} in steps of {}", r.min, r.max, r.step)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        });
        show("SmartShift", dev.smartshift(), |s| {
            let mode = match (s.mode, s.auto_disengage) {
                (WheelMode::FreeSpin, _) => "free spin".to_string(),
                (WheelMode::Ratchet, ALWAYS_RATCHET) => "ratchet, always".to_string(),
                (WheelMode::Ratchet, n) => format!("ratchet, switches to free spin at {n}"),
            };
            match s.torque {
                Some(t) => format!("{mode}; ratchet strength {t}%"),
                None => mode,
            }
        });
        show("Wheel", dev.wheel_state(), |w| {
            format!(
                "natural scrolling {}, high resolution {}",
                on_off(w.inverted),
                on_off(w.high_resolution)
            )
        });
        show("Thumb wheel", dev.thumb_wheel_status(), |t| {
            format!(
                "inverted {}, sent to HeyMouse {}",
                on_off(t.inverted),
                on_off(t.diverted)
            )
        });
        show("Haptics", dev.haptic_config(), |c| {
            let strength = match HapticStrength::from_config(c) {
                HapticStrength::Off => "off",
                HapticStrength::Subtle => "subtle",
                HapticStrength::Medium => "medium",
                HapticStrength::Strong => "strong",
            };
            format!("{strength} (intensity {}%)", c.intensity)
        });
        show("Waveforms", dev.haptic_capabilities(), |c| {
            let names: Vec<_> = c.waveforms().map(Waveform::name).collect();
            if names.is_empty() {
                "none listed".to_string()
            } else {
                names.join(", ")
            }
        });
        ExitCode::SUCCESS
    })
}

/// `heymouse-cli haptic-play <waveform>`.
pub fn play(name: Option<&str>) -> ExitCode {
    let Some(waveform) = name.and_then(Waveform::from_name) else {
        eprintln!("usage: heymouse-cli haptic-play <waveform>");
        eprintln!(
            "waveforms: {}",
            Waveform::all()
                .map(Waveform::name)
                .collect::<Vec<_>>()
                .join(", ")
        );
        eprintln!("`heymouse-cli settings` shows which ones your mouse has");
        return ExitCode::from(2);
    };
    with_first_mouse(|dev| report(dev.play_haptic(waveform)))
}

fn report(result: Result<(), Error>) -> ExitCode {
    match result {
        Ok(()) => {
            println!("  done");
            ExitCode::SUCCESS
        }
        Err(Error::FeatureNotSupported(_)) => {
            eprintln!("  this mouse doesn't have that setting");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("  {e}");
            ExitCode::FAILURE
        }
    }
}

const SET_USAGE: &str = "\
usage: heymouse-cli set <setting> <value>
  dpi 1600                pointer speed, one of the mouse's DPI choices
  smartshift ratchet      wheel always clicks
  smartshift free         wheel always spins freely
  smartshift auto 20      clicks, but a flick switches to free spin (1 to 254, lower is easier)
  torque 50               ratchet strength in percent, on mice that have it
  natural-scroll on|off   main wheel direction
  thumb-invert on|off     thumb wheel direction
  haptics off|subtle|medium|strong   haptic feedback strength (MX Master 4)
  haptics 1..100          exact haptic intensity in percent";

fn parse_on_off(v: &str) -> Option<bool> {
    match v {
        "on" | "true" | "yes" => Some(true),
        "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// `heymouse-cli set <setting> <value>`.
pub fn set(args: &[String]) -> ExitCode {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let bad = || {
        eprintln!("{SET_USAGE}");
        ExitCode::from(2)
    };
    // Check the arguments fully before touching the mouse.
    enum Change {
        Dpi(u16),
        Smart(SmartShiftChange),
        Natural(bool),
        Thumb(bool),
        Haptics(Option<u8>),
    }
    let change = match args.as_slice() {
        ["dpi", v] => match v.parse() {
            Ok(d) => Change::Dpi(d),
            Err(_) => return bad(),
        },
        ["smartshift", "ratchet"] => Change::Smart(SmartShiftChange {
            mode: Some(WheelMode::Ratchet),
            auto_disengage: NonZeroU8::new(ALWAYS_RATCHET),
            torque: None,
        }),
        ["smartshift", "free"] => Change::Smart(SmartShiftChange {
            mode: Some(WheelMode::FreeSpin),
            ..Default::default()
        }),
        ["smartshift", "auto", n] => match n.parse::<u8>() {
            Ok(n @ 1..=254) => Change::Smart(SmartShiftChange {
                mode: Some(WheelMode::Ratchet),
                auto_disengage: NonZeroU8::new(n),
                torque: None,
            }),
            _ => return bad(),
        },
        ["torque", n] => match n.parse::<u8>() {
            Ok(n @ 1..=100) => Change::Smart(SmartShiftChange {
                torque: NonZeroU8::new(n),
                ..Default::default()
            }),
            _ => return bad(),
        },
        ["natural-scroll", v] => match parse_on_off(v) {
            Some(b) => Change::Natural(b),
            None => return bad(),
        },
        ["thumb-invert", v] => match parse_on_off(v) {
            Some(b) => Change::Thumb(b),
            None => return bad(),
        },
        ["haptics", v] => {
            let strength = match *v {
                "off" => Some(HapticStrength::Off),
                "subtle" => Some(HapticStrength::Subtle),
                "medium" => Some(HapticStrength::Medium),
                "strong" => Some(HapticStrength::Strong),
                _ => None,
            };
            match (strength, v.parse::<u8>()) {
                (Some(s), _) => Change::Haptics(s.intensity()),
                (None, Ok(n @ 1..=100)) => Change::Haptics(Some(n)),
                _ => return bad(),
            }
        }
        _ => return bad(),
    };
    with_first_mouse(|dev| {
        let result = match change {
            Change::Dpi(d) => dev.set_dpi(0, d),
            Change::Smart(c) => dev.set_smartshift(c),
            Change::Natural(b) => dev.set_wheel_inverted(b),
            // Keep the thumb wheel's reporting mode as it is; only flip the
            // direction.
            Change::Thumb(b) => dev
                .thumb_wheel_status()
                .and_then(|s| dev.set_thumb_wheel(s.diverted, b)),
            Change::Haptics(i) => dev.set_haptics(i),
        };
        report(result)
    })
}
