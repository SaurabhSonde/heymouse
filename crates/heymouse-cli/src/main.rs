//! HeyMouse developer tools.
//!
//! - `heymouse-cli list`: every Logitech mouse HeyMouse can see, with its
//!   name, connection and battery. Read only.

use std::process::ExitCode;

fn usage() {
    eprintln!("usage: heymouse-cli <command>");
    eprintln!();
    eprintln!("commands:");
    eprintln!("  list       show every Logitech mouse HeyMouse can see (read only)");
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
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}

#[cfg(target_os = "linux")]
mod list {
    use std::io;
    use std::process::ExitCode;

    use hidpp::discovery::{self, Bus, HidppNode};
    use hidpp::hidraw::Hidraw;
    use hidpp::probe::{probe_slot, DeviceSummary};
    use hidpp::{BatteryLevel, Charging};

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
}
