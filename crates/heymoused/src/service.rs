//! The service loop.
//!
//! Every couple of seconds it scans for HID++ nodes and checks whether the
//! settings file changed. In between it listens on every open node for a
//! receiver saying a mouse came back. Mice are only ever sent settings the
//! `hidpp` crate allows; nothing here talks to the mouse directly.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use heymouse_config::{Config, LoadError};
use hidpp::discovery::{self, HidppNode};
use hidpp::hidraw::Hidraw;
use hidpp::probe::probe_slot;
use hidpp::{Device, Transport};

use crate::apply::apply;
use crate::link::{self, LinkEvent};

/// How often to look for new nodes and a changed settings file.
const SCAN_EVERY: Duration = Duration::from_secs(2);
/// How long to listen on each node per turn.
const LISTEN: Duration = Duration::from_millis(100);
/// A mouse that just woke up may not answer at once.
const WAKE_TRIES: [Duration; 3] = [
    Duration::from_millis(300),
    Duration::from_millis(1000),
    Duration::from_millis(2500),
];

struct OpenNode {
    info: HidppNode,
    hidraw: Hidraw,
}

/// The settings file and when it last changed.
struct Settings {
    path: PathBuf,
    config: Config,
    modified: Option<SystemTime>,
}

impl Settings {
    fn modified(path: &Path) -> Option<SystemTime> {
        std::fs::metadata(path).and_then(|m| m.modified()).ok()
    }

    /// Loads the file, or the defaults if there is none. Doesn't write
    /// anything: a missing file stays missing until the user changes a
    /// setting.
    fn load(path: PathBuf) -> Result<Settings, LoadError> {
        let modified = Self::modified(&path);
        let config = heymouse_config::load_or_default(&path)?;
        Ok(Settings {
            path,
            config,
            modified,
        })
    }

    /// Reloads if the file changed. Returns true if the settings changed.
    /// A file with a mistake is reported and the last good settings kept.
    fn reload_if_changed(&mut self) -> bool {
        let modified = Self::modified(&self.path);
        if modified == self.modified {
            return false;
        }
        self.modified = modified;
        match heymouse_config::load_or_default(&self.path) {
            Ok(c) if c == self.config => false,
            Ok(c) => {
                println!("settings changed");
                self.config = c;
                true
            }
            Err(e) => {
                eprintln!("{e}; keeping the settings from before");
                false
            }
        }
    }
}

/// Probes `slot` on `node` and, if it is a mouse, sends the settings.
/// Returns false if nothing answered.
fn apply_to_slot(node: &mut OpenNode, slot: u8, config: &Config) -> bool {
    let long_only = node.info.long_only();
    let summary = match probe_slot(&mut node.hidraw, slot, long_only) {
        Ok(Some(s)) => s,
        Ok(None) => return false,
        Err(e) => {
            eprintln!("{}: slot {slot}: {e}", node.info.dev_path.display());
            return false;
        }
    };
    if !summary.kind.is_some_and(|k| k.is_pointer()) {
        // A keyboard or other device on the same receiver: not ours.
        return true;
    }
    let name = summary.name.as_deref().unwrap_or("Mouse");
    println!("{name} ({}, slot {slot}):", node.info.dev_path.display());
    let mut dev = Device::new(&mut node.hidraw, slot).with_long_only(long_only);
    for line in apply(&mut dev, config) {
        println!("  {line}");
    }
    true
}

fn apply_to_node(node: &mut OpenNode, config: &Config) {
    for slot in node.info.device_indexes() {
        apply_to_slot(node, slot, config);
    }
}

/// After a link-up, the mouse can take a moment to answer.
fn apply_after_wake(node: &mut OpenNode, slot: u8, config: &Config) {
    for wait in WAKE_TRIES {
        thread::sleep(wait);
        if apply_to_slot(node, slot, config) {
            return;
        }
    }
    eprintln!(
        "{}: slot {slot} came back but didn't answer",
        node.info.dev_path.display()
    );
}

pub fn run(path: PathBuf, once: bool) -> ExitCode {
    let mut settings = match Settings::load(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "heymoused {}: settings from {}{}",
        env!("CARGO_PKG_VERSION"),
        settings.path.display(),
        if settings.modified.is_none() {
            " (not there yet, using the defaults)"
        } else {
            ""
        }
    );

    let stop = Arc::new(AtomicBool::new(false));
    {
        let stop = stop.clone();
        if let Err(e) = ctrlc::set_handler(move || stop.store(true, Ordering::SeqCst)) {
            eprintln!("could not catch Ctrl+C: {e}");
        }
    }

    let mut nodes: BTreeMap<PathBuf, OpenNode> = BTreeMap::new();
    let mut next_scan = Instant::now();
    let mut buf = [0u8; 64];
    let mut warned_empty = false;

    while !stop.load(Ordering::SeqCst) {
        if Instant::now() >= next_scan {
            next_scan = Instant::now() + SCAN_EVERY;
            let found = match discovery::scan() {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("could not read /sys/class/hidraw: {e}");
                    Vec::new()
                }
            };
            // Forget nodes that went away (a Bluetooth mouse disconnecting).
            nodes.retain(|p, _| found.iter().any(|n| &n.dev_path == p));
            // Open new ones and send the settings. A Bluetooth mouse that
            // reconnects comes back as a new node.
            for info in found {
                if nodes.contains_key(&info.dev_path) {
                    continue;
                }
                match Hidraw::open(&info.dev_path) {
                    Ok(hidraw) => {
                        let mut node = OpenNode { info, hidraw };
                        apply_to_node(&mut node, &settings.config);
                        nodes.insert(node.info.dev_path.clone(), node);
                    }
                    Err(e) => {
                        eprintln!("could not open {}: {e}", info.dev_path.display());
                        if e.kind() == std::io::ErrorKind::PermissionDenied {
                            eprintln!(
                                "run with sudo for now; the packages will add a udev rule for this"
                            );
                        }
                    }
                }
            }
            if nodes.is_empty() && !warned_empty {
                if once {
                    println!("no Logitech mouse or receiver found");
                } else {
                    println!("no Logitech mouse or receiver found yet; waiting");
                }
                warned_empty = true;
            } else if !nodes.is_empty() {
                warned_empty = false;
            }
            if settings.reload_if_changed() {
                for node in nodes.values_mut() {
                    apply_to_node(node, &settings.config);
                }
            }
            if once {
                break;
            }
        }

        if nodes.is_empty() {
            thread::sleep(LISTEN);
            continue;
        }
        let mut gone = Vec::new();
        for (path, node) in nodes.iter_mut() {
            match node.hidraw.read(&mut buf, LISTEN) {
                Ok(0) => {}
                Ok(n) => match link::parse(&buf[..n]) {
                    Some(LinkEvent::Up { slot, .. }) if node.info.receiver.is_some() => {
                        apply_after_wake(node, slot, &settings.config);
                    }
                    Some(LinkEvent::Down { slot }) => {
                        println!("{}: slot {slot} went to sleep or away", path.display());
                    }
                    _ => {}
                },
                Err(_) => gone.push(path.clone()),
            }
        }
        for p in gone {
            nodes.remove(&p);
        }
    }
    ExitCode::SUCCESS
}
