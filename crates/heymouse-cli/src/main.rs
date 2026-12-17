//! HeyMouse developer tools.
//!
//! - `heymouse-cli list`: every Logitech mouse HeyMouse can see, with its
//!   name, connection and battery. Read only.
//! - `heymouse-cli dump`: every HID++ feature and every button of each mouse,
//!   for confirming feature IDs and reporting new mice. Read only.
//! - `heymouse-cli watch`: divert the extra buttons for a while and print
//!   presses and gesture movement. Gives the buttons back when it stops.

use std::process::ExitCode;

fn usage() {
    eprintln!("usage: heymouse-cli <command>");
    eprintln!();
    eprintln!("commands:");
    eprintln!("  list       show every Logitech mouse HeyMouse can see (read only)");
    eprintln!("  dump       print every feature and button of each mouse (read only)");
    eprintln!("  watch [s]  divert the extra buttons for s seconds (default 30) and print presses");
    eprintln!("  --version  print the version");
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
        "watch" => {
            let seconds = std::env::args()
                .nth(2)
                .and_then(|s| s.parse().ok())
                .unwrap_or(30);
            watch_cmd(seconds)
        }
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}

#[cfg(target_os = "linux")]
mod watch;

#[cfg(target_os = "linux")]
fn watch_cmd(seconds: u64) -> ExitCode {
    watch::run(seconds)
}

#[cfg(not(target_os = "linux"))]
fn watch_cmd(_seconds: u64) -> ExitCode {
    eprintln!("heymouse-cli watch only works on Linux");
    ExitCode::FAILURE
}

#[cfg(target_os = "linux")]
mod list {
    use std::io;
    use std::process::ExitCode;

    use hidpp::discovery::{self, Bus, HidppNode};
    use hidpp::feature_ids;
    use hidpp::features::reprog_controls::control_name;
    use hidpp::hidraw::Hidraw;
    use hidpp::probe::{probe_slot, DeviceSummary};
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
                match probe_slot(&mut hidraw, index, node.long_only()) {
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
                let summary = match probe_slot(&mut hidraw, index, node.long_only()) {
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
