//! HeyMouse developer tools.
//!
//! - `heymouse-cli list`: every Logitech mouse HeyMouse can see, with its
//!   name, connection and battery. Read only.
//! - `heymouse-cli dump`: every HID++ feature and every button of each mouse,
//!   for confirming feature IDs and reporting new mice. Read only.
//! - `heymouse-cli watch`: divert the extra buttons for a while and print
//!   presses and gesture movement. Gives the buttons back when it stops.
//!   With `--map back=key:Ctrl+Z` it also carries out actions.
//! - `heymouse-cli settings`: pointer speed, SmartShift, wheels and haptics.
//!   Read only. `heymouse-cli set ...` changes one of them.
//! - `heymouse-cli haptic-play <waveform>`: feel one of the built-in
//!   haptic waveforms.
//! - `heymouse-cli try <action>`: perform one action through the virtual
//!   keyboard and mouse, without a mouse attached.

use std::process::ExitCode;

fn usage() {
    eprintln!("usage: heymouse-cli <command>");
    eprintln!();
    eprintln!("commands:");
    eprintln!("  list       show every Logitech mouse HeyMouse can see (read only)");
    eprintln!("  dump       print every feature and button of each mouse (read only)");
    eprintln!("  watch [s] [--map BUTTON=ACTION]...");
    eprintln!(
        "             divert the extra buttons for s seconds (default 30) and print presses;"
    );
    eprintln!("             with --map, also do ACTION when BUTTON is pressed;");
    eprintln!("             with --gestures, hold the gesture button and move: tap or swipe");
    eprintln!("  try ACTION do one action through the virtual keyboard and mouse");
    eprintln!("  settings   show pointer speed, SmartShift, wheels and haptics (read only)");
    eprintln!("  set ...    change one of those; run `heymouse-cli set` for the list");
    eprintln!("  haptic-play WAVEFORM   play a built-in haptic waveform (MX Master 4)");
    eprintln!("  --version  print the version");
    eprintln!();
    eprintln!("buttons: back, forward, gesture, middle, smartshift, or a control id like 0x53;");
    eprintln!("         gesture-tap, gesture-up, gesture-down, gesture-left, gesture-right");
    eprintln!("actions: key:Ctrl+Shift+T  click:back  scroll:down  scroll:up:3  media:play-pause");
    eprintln!("         run:COMMAND  profile:NAME  ring  none");
}

fn main() -> ExitCode {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    match cmd.as_str() {
        "--version" | "-V" => {
            println!("heymouse-cli {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "list" => list::run(),
        "dump" => list::dump(),
        "watch" => match parse_watch_args(std::env::args().skip(2)) {
            Ok(plan) => watch_cmd(plan),
            Err(e) => {
                eprintln!("{e}");
                usage();
                ExitCode::from(2)
            }
        },
        "settings" => settings_cmd(),
        "haptic-play" => play_cmd(std::env::args().nth(2).as_deref()),
        "set" => set_cmd(&std::env::args().skip(2).collect::<Vec<_>>()),
        "try" => {
            let text: Vec<String> = std::env::args().skip(2).collect();
            match text.join(" ").parse::<Action>() {
                Ok(action) => try_cmd(&action),
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(2)
                }
            }
        }
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}

/// A button named on the command line, by name or control id.
fn parse_button(name: &str) -> Result<u16, String> {
    let n = name.trim().to_ascii_lowercase();
    let cid = match n.as_str() {
        "back" => 0x0053,
        "forward" => 0x0056,
        "gesture" => 0x00C3,
        "middle" => 0x0052,
        "smartshift" => 0x00C4,
        _ => {
            let hex = n.strip_prefix("0x").ok_or_else(|| {
                format!("\"{name}\" isn't a button; use back, forward, gesture, middle, smartshift or an id like 0x53")
            })?;
            u16::from_str_radix(hex, 16).map_err(|_| format!("\"{name}\" isn't a control id"))?
        }
    };
    if cid == 0x0050 || cid == 0x0051 {
        return Err(
            "left and right click can't be remapped from here, so the mouse stays usable".into(),
        );
    }
    Ok(cid)
}

/// The gesture button's id.
pub(crate) const GESTURE_CID: u16 = 0x00C3;

/// What `heymouse-cli watch` was asked to do.
#[derive(Debug, Default)]
pub struct WatchPlan {
    pub seconds: u64,
    /// Buttons that do an action when pressed.
    pub maps: Vec<(u16, Action)>,
    /// When set, the gesture button does gestures instead.
    pub gestures: Option<GestureActions>,
}

fn gesture_name(name: &str) -> Option<Gesture> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "gesture-tap" => Gesture::Tap,
        "gesture-up" => Gesture::Swipe(SwipeDirection::Up),
        "gesture-down" => Gesture::Swipe(SwipeDirection::Down),
        "gesture-left" => Gesture::Swipe(SwipeDirection::Left),
        "gesture-right" => Gesture::Swipe(SwipeDirection::Right),
        _ => return None,
    })
}

fn parse_watch_args(args: impl Iterator<Item = String>) -> Result<WatchPlan, String> {
    let mut seconds = 30;
    let mut maps = Vec::new();
    let mut gestures: Option<GestureActions> = None;
    let mut args = args.peekable();
    while let Some(arg) = args.next() {
        if arg == "--gestures" {
            gestures.get_or_insert_with(GestureActions::default);
            continue;
        }
        let spec = if arg == "--map" {
            args.next().ok_or("--map needs BUTTON=ACTION after it")?
        } else if let Some(rest) = arg.strip_prefix("--map=") {
            rest.to_string()
        } else if let Ok(n) = arg.parse::<u64>() {
            seconds = n;
            continue;
        } else {
            return Err(format!("unexpected argument \"{arg}\""));
        };
        let (button, action) = spec
            .split_once('=')
            .ok_or_else(|| format!("\"{spec}\" should look like back=key:Ctrl+Z"))?;
        let action: Action = action.parse().map_err(|e| format!("{button}: {e}"))?;
        if let Some(g) = gesture_name(button) {
            gestures
                .get_or_insert_with(GestureActions::default)
                .set(g, action);
            continue;
        }
        let cid = parse_button(button)?;
        maps.retain(|(c, _)| *c != cid);
        maps.push((cid, action));
    }
    if gestures.is_some() && maps.iter().any(|(c, _)| *c == GESTURE_CID) {
        return Err(
            "the gesture button can do gestures or one action, not both; drop --map gesture=... or the gesture maps".into(),
        );
    }
    Ok(WatchPlan {
        seconds,
        maps,
        gestures,
    })
}

use heymouse_actions::{Action, Gesture, GestureActions, SwipeDirection};

#[cfg(target_os = "linux")]
mod find;
#[cfg(target_os = "linux")]
mod settings;
#[cfg(target_os = "linux")]
mod watch;

#[cfg(target_os = "linux")]
fn settings_cmd() -> ExitCode {
    settings::show_all()
}

#[cfg(target_os = "linux")]
fn set_cmd(args: &[String]) -> ExitCode {
    settings::set(args)
}

#[cfg(target_os = "linux")]
fn play_cmd(name: Option<&str>) -> ExitCode {
    settings::play(name)
}

#[cfg(not(target_os = "linux"))]
fn play_cmd(_name: Option<&str>) -> ExitCode {
    eprintln!("heymouse-cli haptic-play only works on Linux");
    ExitCode::FAILURE
}

#[cfg(not(target_os = "linux"))]
fn settings_cmd() -> ExitCode {
    eprintln!("heymouse-cli settings only works on Linux");
    ExitCode::FAILURE
}

#[cfg(not(target_os = "linux"))]
fn set_cmd(_args: &[String]) -> ExitCode {
    eprintln!("heymouse-cli set only works on Linux");
    ExitCode::FAILURE
}

#[cfg(target_os = "linux")]
fn watch_cmd(plan: WatchPlan) -> ExitCode {
    watch::run(plan)
}

#[cfg(target_os = "linux")]
fn try_cmd(action: &Action) -> ExitCode {
    watch::try_action(action)
}

#[cfg(not(target_os = "linux"))]
fn watch_cmd(_plan: WatchPlan) -> ExitCode {
    eprintln!("heymouse-cli watch only works on Linux");
    ExitCode::FAILURE
}

#[cfg(not(target_os = "linux"))]
fn try_cmd(_action: &Action) -> ExitCode {
    eprintln!("heymouse-cli try only works on Linux");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Result<(u64, Vec<(u16, Action)>), String> {
        parse_watch_args(s.split_whitespace().map(String::from)).map(|p| (p.seconds, p.maps))
    }

    fn plan(s: &str) -> Result<WatchPlan, String> {
        parse_watch_args(s.split_whitespace().map(String::from))
    }

    #[test]
    fn gesture_args() {
        assert!(plan("").unwrap().gestures.is_none());
        assert_eq!(
            plan("--gestures").unwrap().gestures,
            Some(GestureActions::default())
        );
        let g = plan("--map gesture-left=media:previous")
            .unwrap()
            .gestures
            .unwrap();
        assert_eq!(g.left.to_string(), "media:previous");
        assert_eq!(g.tap, GestureActions::default().tap);
        assert!(plan("--gestures --map gesture=none").is_err());
        assert!(plan("--map gesture-sideways=none").is_err());
    }

    #[test]
    fn watch_args() {
        assert_eq!(args("").unwrap(), (30, vec![]));
        assert_eq!(args("10").unwrap(), (10, vec![]));
        let (s, m) = args("--map back=key:Ctrl+Z 20 --map=gesture=media:mute").unwrap();
        assert_eq!(s, 20);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].0, 0x53);
        assert_eq!(m[0].1.to_string(), "key:Ctrl+Z");
        assert_eq!(m[1].0, 0xC3);
        // A later map for the same button replaces the earlier one.
        let (_, m) = args("--map back=none --map 0x53=ring").unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].1, Action::OpenRing);
    }

    #[test]
    fn watch_args_errors() {
        assert!(args("--map").is_err());
        assert!(args("--map back").is_err());
        assert!(args("--map thumb=none").is_err());
        assert!(args("--map back=jump").is_err());
        assert!(args("--map 0x50=none").is_err());
        assert!(args("--map left=none").is_err());
        assert!(args("--verbose").is_err());
    }
}

#[cfg(target_os = "linux")]
mod list {
    use std::io;
    use std::process::ExitCode;

    use hidpp::discovery::{self, Bus, HidppNode};
    use hidpp::feature_ids;
    use hidpp::features::reprog_controls::control_name;
    use hidpp::hidraw::Hidraw;
    use hidpp::probe::{probe_slot_retrying, DeviceSummary, DIRECT_PROBE_TRIES, RETRY_PAUSE};
    use hidpp::{BatteryLevel, Charging, Device};

    pub fn run() -> ExitCode {
        let nodes = match discovery::scan() {
            Ok(n) => n,
            Err(e) => {
                eprintln!("could not read /sys/class/hidraw: {e}");
                return ExitCode::FAILURE;
            }
        };
        if nodes.is_empty() {
            println!("No Logitech HID++ devices found.");
            println!("Is the receiver plugged in, or the mouse paired over Bluetooth?");
            print_skipped();
            return ExitCode::SUCCESS;
        }
        let mut failed = false;
        for node in &nodes {
            print_node(node);
            let mut hidraw = match Hidraw::open(&node.dev_path) {
                Ok(h) => h,
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                    println!(
                        "  can't open {}: permission denied",
                        node.dev_path.display()
                    );
                    println!(
                        "  run with sudo for now; the HeyMouse package adds a udev rule for this"
                    );
                    failed = true;
                    continue;
                }
                Err(e) => {
                    println!("  can't open {}: {e}", node.dev_path.display());
                    failed = true;
                    continue;
                }
            };
            let mut found = 0;
            for index in node.device_indexes() {
                match probe_slot_retrying(
                    &mut hidraw,
                    index,
                    node.long_only(),
                    tries(node),
                    RETRY_PAUSE,
                ) {
                    Ok(Some(dev)) => {
                        found += 1;
                        print_device(&dev, node.receiver.is_some());
                    }
                    Ok(None) => {}
                    Err(e) => println!("  slot {index}: error: {e}"),
                }
            }
            if found == 0 {
                println!("  no devices answered (asleep? move the mouse and try again)");
            }
        }
        if failed {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    }

    /// Prints every feature and control of every mouse found. Read only:
    /// uses Root, FeatureSet and the read functions of 0x1B04, nothing else.
    pub fn dump() -> ExitCode {
        let nodes = match discovery::scan() {
            Ok(n) => n,
            Err(e) => {
                eprintln!("could not read /sys/class/hidraw: {e}");
                return ExitCode::FAILURE;
            }
        };
        if nodes.is_empty() {
            println!("No Logitech HID++ devices found.");
            print_skipped();
            return ExitCode::SUCCESS;
        }
        println!("heymouse-cli {} feature dump", env!("CARGO_PKG_VERSION"));
        let mut failed = false;
        for node in &nodes {
            println!();
            print_node(node);
            let mut hidraw = match Hidraw::open(&node.dev_path) {
                Ok(h) => h,
                Err(e) => {
                    println!("  can't open {}: {e}", node.dev_path.display());
                    failed = true;
                    continue;
                }
            };
            for index in node.device_indexes() {
                let summary = match probe_slot_retrying(
                    &mut hidraw,
                    index,
                    node.long_only(),
                    tries(node),
                    RETRY_PAUSE,
                ) {
                    Ok(Some(s)) => s,
                    Ok(None) => continue,
                    Err(e) => {
                        println!("  slot {index}: error: {e}");
                        continue;
                    }
                };
                println!();
                print_device(&summary, node.receiver.is_some());
                if !summary.protocol.has_features() {
                    println!("    HID++ 1.0 device: no feature list");
                    continue;
                }
                let mut dev = Device::new(&mut hidraw, index).with_long_only(node.long_only());
                dump_device(&mut dev);
            }
        }
        if failed {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    }

    fn dump_device<T: hidpp::Transport>(dev: &mut Device<T>) {
        let features = match dev.enumerate_features() {
            Ok(f) => f,
            Err(e) => {
                println!("    could not list features: {e}");
                return;
            }
        };
        println!("    features ({}):", features.len());
        println!("      idx  id      ver  flags  name");
        for f in &features {
            let mut flags = String::new();
            for (on, c) in [
                (f.flags.obsolete(), 'o'),
                (f.flags.hidden(), 'h'),
                (f.flags.engineering(), 'e'),
            ] {
                flags.push(if on { c } else { '-' });
            }
            let name = feature_ids::name(f.id).unwrap_or("");
            let note = if feature_ids::is_forbidden(f.id) {
                "  (never used by HeyMouse)"
            } else {
                ""
            };
            println!(
                "      {:>3}  {:#06x}  {:>3}  {flags:<5}  {name}{note}",
                f.index, f.id, f.version
            );
        }

        if !features
            .iter()
            .any(|f| f.id == feature_ids::REPROG_CONTROLS_V4)
        {
            return;
        }
        let controls = match dev.controls() {
            Ok(c) => c,
            Err(e) => {
                println!("    could not list controls: {e}");
                return;
            }
        };
        println!("    controls ({}):", controls.len());
        println!("      cid     task    pos  grp  divert  rawxy  now    name");
        for c in &controls {
            let now = match dev.control_reporting(c.cid) {
                Ok(r) if r.persistently_diverted() => "PERSIST",
                Ok(r) if r.diverted() => "divert",
                Ok(_) => "normal",
                Err(_) => "?",
            };
            println!(
                "      {:#06x}  {:#06x}  {:>3}  {:>3}  {:<6}  {:<5}  {now:<6} {}",
                c.cid,
                c.task_id,
                c.position,
                c.group,
                if c.flags.divertable() { "yes" } else { "no" },
                if c.flags.raw_xy() { "yes" } else { "no" },
                control_name(c.cid).unwrap_or("")
            );
        }
    }

    /// A mouse on Bluetooth can miss the first ping while it wakes up, so it
    /// gets a few tries; receiver slots get one.
    fn tries(node: &HidppNode) -> u32 {
        if node.receiver.is_some() {
            1
        } else {
            DIRECT_PROBE_TRIES
        }
    }

    /// Lists the Logitech hidraw nodes that discovery passed over, with the
    /// reason, so a missed device can be reported from one command.
    fn print_skipped() {
        let skipped = hidpp::discovery::skipped();
        if skipped.is_empty() {
            println!("No Logitech hidraw nodes at all in /sys/class/hidraw.");
            return;
        }
        println!();
        println!("Logitech hidraw nodes that were passed over:");
        for (path, name, reason) in skipped {
            println!("  {} ({name}): {reason}", path.display());
        }
    }

    fn print_node(node: &HidppNode) {
        let how = match (node.bus, node.receiver) {
            (_, Some(kind)) => format!("{kind:?} receiver"),
            (Bus::Bluetooth, None) => "Bluetooth".to_string(),
            (Bus::Usb, None) => "USB cable".to_string(),
            (Bus::Other(code), None) => format!("bus {code:#06x}"),
        };
        println!(
            "{}  {}  ({how}, {:04x}:{:04x})",
            node.dev_path.display(),
            node.name,
            node.vendor_id,
            node.product_id
        );
    }

    fn print_device(dev: &DeviceSummary, on_receiver: bool) {
        let slot = if on_receiver {
            format!("slot {}", dev.index)
        } else {
            "direct".to_string()
        };
        let name = dev.name.as_deref().unwrap_or("(no name)");
        let kind = dev
            .kind
            .map(|k| format!("{k:?}").to_lowercase())
            .unwrap_or_else(|| "unknown type".into());
        println!(
            "  {slot}: {name}, {kind}, HID++ {}.{}",
            dev.protocol.major, dev.protocol.minor
        );
        if let Some(b) = dev.battery {
            let level = match (b.percent, b.level) {
                (Some(p), _) => format!("{p}%"),
                (None, BatteryLevel::Full) => "full".into(),
                (None, BatteryLevel::Good) => "good".into(),
                (None, BatteryLevel::Low) => "low".into(),
                (None, BatteryLevel::Critical) => "critical".into(),
                (None, BatteryLevel::Unknown) => "unknown".into(),
            };
            let charging = match b.charging {
                Charging::Charging | Charging::ChargingSlow => ", charging",
                Charging::Full => ", fully charged",
                Charging::Error => ", charging error",
                _ => "",
            };
            println!("    battery {level}{charging}");
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod list {
    use std::process::ExitCode;

    pub fn run() -> ExitCode {
        eprintln!("heymouse-cli list only works on Linux");
        ExitCode::FAILURE
    }

    pub fn dump() -> ExitCode {
        eprintln!("heymouse-cli dump only works on Linux");
        ExitCode::FAILURE
    }
}
