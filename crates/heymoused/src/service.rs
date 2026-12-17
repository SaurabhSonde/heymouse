//! The service loop.
//!
//! Every couple of seconds it scans for HID++ nodes and checks whether the
//! settings file changed. In between it listens on every open node for a
//! receiver saying a mouse came back, and handles what the D-Bus interface
//! passes on. Mice are only ever sent settings the `hidpp` crate allows;
//! nothing here talks to the mouse directly.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use hidpp::discovery::{self, Bus as HidBus, HidppNode, ReceiverKind};
use hidpp::hidraw::Hidraw;
use hidpp::probe::probe_slot;
use hidpp::{Device, Transport};

use crate::apply::apply;
use crate::conflicts;
use crate::dbus::{Bus, Command, StartError};
use crate::link::{self, LinkEvent};
use crate::shared::{DeviceInfo, Focus, Shared, State};

/// How often to look for new nodes and a changed settings file.
const SCAN_EVERY: Duration = Duration::from_secs(2);
/// How often to look for Solaar and logiops.
const CONFLICTS_EVERY: Duration = Duration::from_secs(10);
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

impl OpenNode {
    /// `hidraw3`, the start of every device id on this node.
    fn short_name(&self) -> String {
        self.info
            .dev_path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    }

    fn connection(&self) -> &'static str {
        match (self.info.receiver, self.info.bus) {
            (Some(ReceiverKind::Bolt), _) => "Bolt receiver",
            (Some(ReceiverKind::Unifying), _) => "Unifying receiver",
            (Some(_), _) => "Logitech receiver",
            (None, HidBus::Bluetooth) => "Bluetooth",
            (None, _) => "USB",
        }
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Reloads the file if it changed on disk. Returns true if the settings
/// are different now. A file with a mistake is reported and the last good
/// settings are kept.
fn reload_if_changed(shared: &Shared, last_modified: &mut Option<SystemTime>) -> bool {
    let path = shared.lock().path.clone();
    let now = modified(&path);
    if now == *last_modified {
        return false;
    }
    *last_modified = now;
    match heymouse_config::load_or_default(&path) {
        Ok(c) => {
            let mut state = shared.lock();
            if c == state.config {
                false
            } else {
                println!("settings changed");
                state.config = c;
                true
            }
        }
        Err(e) => {
            eprintln!("{e}; keeping the settings from before");
            false
        }
    }
}

/// Probes `slot` on `node` and, if it is a mouse, sends the settings and
/// records it. Returns `None` if nothing answered, otherwise whether the
/// device list changed.
fn apply_to_slot(node: &mut OpenNode, slot: u8, shared: &Shared) -> Option<bool> {
    let long_only = node.info.long_only();
    let summary = match probe_slot(&mut node.hidraw, slot, long_only) {
        Ok(Some(s)) => s,
        Ok(None) => return None,
        Err(e) => {
            eprintln!("{}: slot {slot}: {e}", node.info.dev_path.display());
            return None;
        }
    };
    if !summary.kind.is_some_and(|k| k.is_pointer()) {
        // A keyboard or other device on the same receiver: not ours.
        return Some(false);
    }
    let name = summary.name.clone().unwrap_or_else(|| "Mouse".into());
    println!("{name} ({}, slot {slot}):", node.info.dev_path.display());
    let config = shared.lock().config.clone();
    let info = DeviceInfo {
        id: format!("{}/{slot}", node.short_name()),
        name,
        connection: node.connection().into(),
        battery: summary.battery.and_then(|b| b.percent),
    };
    let mut dev = Device::new(&mut node.hidraw, slot).with_long_only(long_only);
    for line in apply(&mut dev, &config) {
        println!("  {line}");
    }
    Some(shared.lock().upsert_device(info))
}

/// Returns whether the device list changed.
fn apply_to_node(node: &mut OpenNode, shared: &Shared) -> bool {
    let mut changed = false;
    for slot in node.info.device_indexes() {
        changed |= apply_to_slot(node, slot, shared).unwrap_or(false);
    }
    changed
}

/// After a link-up, the mouse can take a moment to answer.
fn apply_after_wake(node: &mut OpenNode, slot: u8, shared: &Shared) -> bool {
    for wait in WAKE_TRIES {
        thread::sleep(wait);
        if let Some(changed) = apply_to_slot(node, slot, shared) {
            return changed;
        }
    }
    eprintln!(
        "{}: slot {slot} came back but didn't answer",
        node.info.dev_path.display()
    );
    false
}

/// Things that happened during one turn, to tell D-Bus clients about.
#[derive(Default)]
struct News {
    devices: bool,
    config: bool,
    focus: bool,
    profile: bool,
}

impl News {
    fn send(mut self, bus: Option<&Bus>, shared: &Shared) {
        // A new focus or new settings can mean a new profile.
        if self.focus || self.config {
            let mut state = shared.lock();
            if state.update_active_profile() {
                println!("profile: {}", state.active.name);
                self.profile = true;
            }
        }
        let Some(bus) = bus else { return };
        if self.devices {
            bus.devices_changed();
        }
        if self.config {
            bus.config_changed();
        }
        if self.focus {
            let focus: Focus = shared.lock().focus.clone();
            bus.focus_changed(&focus);
        }
        if self.profile {
            let active = shared.lock().active.clone();
            bus.active_profile_changed(&active);
        }
    }
}

fn update_conflicts(shared: &Shared) {
    let found = conflicts::scan();
    let mut state = shared.lock();
    if found != state.conflicts {
        if !found.is_empty() {
            eprintln!(
                "{} is running too; it may undo HeyMouse's settings",
                found.join(" and ")
            );
        }
        state.conflicts = found;
    }
}

pub fn run(path: PathBuf, once: bool) -> ExitCode {
    let mut last_modified = modified(&path);
    let config = match heymouse_config::load_or_default(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "heymoused {}: settings from {}{}",
        env!("CARGO_PKG_VERSION"),
        path.display(),
        if last_modified.is_none() {
            " (not there yet, using the defaults)"
        } else {
            ""
        }
    );
    let shared = Shared::new(State {
        path,
        config,
        devices: Vec::new(),
        focus: Focus::default(),
        active: Default::default(),
        conflicts: Vec::new(),
    });
    update_conflicts(&shared);

    let (tx, commands): (_, Receiver<Command>) = mpsc::channel();
    let bus = if once {
        None
    } else {
        match Bus::start(shared.clone(), tx) {
            Ok(b) => {
                println!("on D-Bus as {}", crate::dbus::NAME);
                Some(b)
            }
            Err(StartError::AlreadyRunning) => {
                eprintln!("another heymoused is already running; stopping this one");
                return ExitCode::FAILURE;
            }
            Err(e) => {
                eprintln!("{e}; the app won't be able to reach the service");
                None
            }
        }
    };

    let stop = Arc::new(AtomicBool::new(false));
    {
        let stop = stop.clone();
        if let Err(e) = ctrlc::set_handler(move || stop.store(true, Ordering::SeqCst)) {
            eprintln!("could not catch Ctrl+C: {e}");
        }
    }

    let mut nodes: BTreeMap<PathBuf, OpenNode> = BTreeMap::new();
    let mut next_scan = Instant::now();
    let mut next_conflicts = Instant::now() + CONFLICTS_EVERY;
    let mut buf = [0u8; 64];
    let mut warned_empty = false;

    while !stop.load(Ordering::SeqCst) {
        let mut news = News::default();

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
            let before = nodes.len();
            nodes.retain(|p, node| {
                let keep = found.iter().any(|n| &n.dev_path == p);
                if !keep {
                    news.devices |= shared
                        .lock()
                        .remove_devices(&format!("{}/", node.short_name()));
                }
                keep
            });
            news.devices |= nodes.len() != before;
            // Open new ones and send the settings. A Bluetooth mouse that
            // reconnects comes back as a new node.
            for info in found {
                if nodes.contains_key(&info.dev_path) {
                    continue;
                }
                match Hidraw::open(&info.dev_path) {
                    Ok(hidraw) => {
                        let mut node = OpenNode { info, hidraw };
                        news.devices |= apply_to_node(&mut node, &shared);
                        nodes.insert(node.info.dev_path.clone(), node);
                    }
                    Err(e) => {
                        eprintln!("could not open {}: {e}", info.dev_path.display());
                        if e.kind() == std::io::ErrorKind::PermissionDenied {
                            // Running as root would lose the session bus,
                            // so point at a per-user grant instead.
                            eprintln!(
                                "for now, allow it with: sudo setfacl -m u:$USER:rw {} \
                                 (the packages will add a udev rule for this)",
                                info.dev_path.display()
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
            if reload_if_changed(&shared, &mut last_modified) {
                news.config = true;
                for node in nodes.values_mut() {
                    news.devices |= apply_to_node(node, &shared);
                }
            }
            if Instant::now() >= next_conflicts {
                next_conflicts = Instant::now() + CONFLICTS_EVERY;
                update_conflicts(&shared);
            }
            if once {
                break;
            }
        }

        for cmd in commands.try_iter() {
            match cmd {
                Command::Reapply => {
                    println!("settings changed from the app");
                    // The file was just written; don't reload it again.
                    last_modified = modified(&shared.lock().path);
                    news.config = true;
                    for node in nodes.values_mut() {
                        news.devices |= apply_to_node(node, &shared);
                    }
                }
                Command::FocusChanged => news.focus = true,
            }
        }

        if nodes.is_empty() {
            news.send(bus.as_ref(), &shared);
            thread::sleep(LISTEN);
            continue;
        }
        let mut gone = Vec::new();
        for (path, node) in nodes.iter_mut() {
            match node.hidraw.read(&mut buf, LISTEN) {
                Ok(0) => {}
                Ok(n) => match link::parse(&buf[..n]) {
                    Some(LinkEvent::Up { slot, .. }) if node.info.receiver.is_some() => {
                        news.devices |= apply_after_wake(node, slot, &shared);
                    }
                    Some(LinkEvent::Down { slot }) => {
                        println!("{}: slot {slot} went to sleep or away", path.display());
                        news.devices |= shared
                            .lock()
                            .remove_devices(&format!("{}/{slot}", node.short_name()));
                    }
                    _ => {}
                },
                Err(_) => gone.push(path.clone()),
            }
        }
        for p in gone {
            if let Some(node) = nodes.remove(&p) {
                news.devices |= shared
                    .lock()
                    .remove_devices(&format!("{}/", node.short_name()));
            }
        }
        news.send(bus.as_ref(), &shared);
    }
    ExitCode::SUCCESS
}
