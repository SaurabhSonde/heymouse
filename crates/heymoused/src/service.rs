//! The service loop.
//!
//! Every couple of seconds it scans for HID++ nodes and checks whether the
//! settings file changed. In between it listens on every open node for a
//! receiver saying a mouse came back, and handles what the D-Bus interface
//! passes on. Mice are only ever sent settings the `hidpp` crate allows;
//! nothing here talks to the mouse directly.
//!
//! Buttons the active profile changes are diverted, and their presses are
//! read in the same loop and carried out through a virtual keyboard and
//! mouse (uinput). On a clean stop (Ctrl+C or `systemctl --user stop`)
//! every button is given back; if the service is killed, the mouse gives
//! them back itself the next time it sleeps.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use hidpp::discovery::{self, Bus as HidBus, HidppNode, ReceiverKind};
use hidpp::features::reprog_controls::ButtonEdge;
use hidpp::hidraw::Hidraw;
use hidpp::probe::probe_slot;
use hidpp::{Device, Report, Transport};

use heymouse_actions::{Runner, UinputSink};
use heymouse_config::HapticPattern;

use crate::apply::apply;
use crate::buttons::Output;
use crate::conflicts;
use crate::dbus::{Bus, Command, StartError};
use crate::link::{self, LinkEvent};
use crate::mouse_buttons::{run_outputs, RingSignal, SlotButtons};
use crate::pointer;
use crate::shared::{DeviceInfo, Focus, Shared, State};
use crate::wheels::{SlotWheels, Turned};

/// How often to look for new nodes and a changed settings file.
const SCAN_EVERY: Duration = Duration::from_secs(2);
/// How often to look for Solaar and logiops.
const CONFLICTS_EVERY: Duration = Duration::from_secs(10);
/// How long one turn listens, shared between the open nodes. Short, so a
/// press on one receiver never waits long behind another.
const LISTEN: Duration = Duration::from_millis(40);
/// A mouse that just woke up may not answer at once.
const WAKE_TRIES: [Duration; 3] = [
    Duration::from_millis(300),
    Duration::from_millis(1000),
    Duration::from_millis(2500),
];

struct OpenNode {
    info: HidppNode,
    hidraw: Hidraw,
    /// Button state for each mouse on this node, by slot.
    buttons: BTreeMap<u8, SlotButtons>,
    /// Wheels the service scrolls for, by slot (see the wheels module).
    wheels: BTreeMap<u8, SlotWheels>,
    /// Reports that arrived while the service was waiting for a reply.
    pending: Vec<Report>,
    /// For a mouse connected directly: its ordinary click and wheel
    /// reports, read only to tell the app which control you touch.
    pointer: Option<pointer::Watch>,
}

impl OpenNode {
    fn new(info: HidppNode, hidraw: Hidraw) -> Self {
        let pointer = if info.receiver.is_none() {
            pointer_layout(&info.dev_path).map(pointer::Watch::new)
        } else {
            None
        };
        OpenNode {
            info,
            hidraw,
            buttons: BTreeMap::new(),
            wheels: BTreeMap::new(),
            pending: Vec::new(),
            pointer,
        }
    }
}

/// Where a directly connected mouse puts its clicks and wheels, from the
/// node's report descriptor in sysfs.
fn pointer_layout(dev_path: &Path) -> Option<pointer::Layout> {
    let name = dev_path.file_name()?;
    let desc = std::fs::read(
        Path::new("/sys/class/hidraw")
            .join(name)
            .join("device/report_descriptor"),
    )
    .ok()?;
    let layout = pointer::Layout::from_descriptor(&desc);
    match &layout {
        Some(l) => println!(
            "{}: clicks and wheels in {}",
            dev_path.display(),
            l.describe()
        ),
        None => println!(
            "{}: no click report found; only diverted buttons light up in the app",
            dev_path.display()
        ),
    }
    layout
}

/// What the loop needs to handle buttons.
struct Input {
    /// False with `--once`: diverting buttons and then exiting would leave
    /// them dead until the mouse sleeps.
    enabled: bool,
    /// The virtual keyboard and mouse, when /dev/uinput could be opened.
    runner: Option<Runner<UinputSink>>,
    /// An open action ring was closed by a profile switch, sleep or
    /// disconnect, so the overlay must be told to go away.
    ring_closed: bool,
}

impl Input {
    /// Lifts keys held for buttons that are gone. Releases need no mouse.
    fn release(&mut self, outputs: Vec<Output>) {
        for out in outputs {
            match out {
                Output::Release(cid) => {
                    if let Some(r) = self.runner.as_mut() {
                        if let Err(e) = r.release(cid) {
                            eprintln!("could not lift a held key: {e}");
                        }
                    }
                }
                Output::HideRing => self.ring_closed = true,
                _ => {}
            }
        }
    }
}

impl OpenNode {
    /// `hidraw3`, the start of every device id on this node.
    fn short_name(&self) -> String {
        self.info
            .dev_path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    }

    /// The device id of a mouse connected directly to this node.
    fn direct_device(&self) -> String {
        format!(
            "{}/{}",
            self.short_name(),
            hidpp::report::DIRECT_DEVICE_INDEX
        )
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
///
/// `fresh` means the mouse just appeared or woke up, so it has forgotten
/// any diverted buttons and they are read again.
fn apply_to_slot(
    node: &mut OpenNode,
    slot: u8,
    shared: &Shared,
    input: &mut Input,
    fresh: bool,
) -> Option<bool> {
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
    let (config, profile) = {
        let s = shared.lock();
        (s.config.clone(), s.active.id.clone())
    };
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
    if input.enabled {
        if fresh {
            if let Some(mut old) = node.buttons.remove(&slot) {
                input.release(old.forget());
            }
        }
        if let Some(b) = node.buttons.get_mut(&slot) {
            let out = b.set_profile(&config, &profile);
            input.release(out);
        } else {
            match SlotButtons::open(&mut dev, &config, &profile) {
                Ok(Some(b)) => {
                    node.buttons.insert(slot, b);
                }
                Ok(None) => println!("  {:<14} not on this mouse", "buttons"),
                Err(e) => println!("  {:<14} failed: {e}", "buttons"),
            }
        }
        if let Some(b) = node.buttons.get_mut(&slot) {
            for line in b.sync(&mut dev, input.runner.is_some()) {
                println!("  {:<14} {line}", "buttons");
            }
        }
        let w = node.wheels.entry(slot).or_default();
        if fresh {
            // It woke up or just appeared: it has given its wheels back.
            w.forget();
        }
        for line in w.sync(&mut dev, &config, input.runner.is_some()) {
            println!("  {:<14} {line}", "wheels");
        }
    }
    node.pending.extend(dev.take_events());
    Some(shared.lock().upsert_device(info))
}

/// Returns whether the device list changed.
fn apply_to_node(node: &mut OpenNode, shared: &Shared, input: &mut Input, fresh: bool) -> bool {
    let mut changed = false;
    for slot in node.info.device_indexes() {
        changed |= apply_to_slot(node, slot, shared, input, fresh).unwrap_or(false);
    }
    changed
}

/// Moves every mouse's buttons to the active profile, after it changed.
fn retarget_buttons(nodes: &mut BTreeMap<PathBuf, OpenNode>, shared: &Shared, input: &mut Input) {
    let (config, profile) = {
        let s = shared.lock();
        (s.config.clone(), s.active.id.clone())
    };
    for node in nodes.values_mut() {
        let long_only = node.info.long_only();
        for (slot, b) in node.buttons.iter_mut() {
            let out = b.set_profile(&config, &profile);
            input.release(out);
            let mut dev = Device::new(&mut node.hidraw, *slot).with_long_only(long_only);
            for line in b.sync(&mut dev, input.runner.is_some()) {
                println!("{}: {line}", node.info.dev_path.display());
            }
            node.pending.extend(dev.take_events());
        }
    }
}

/// Handles one report that isn't about the receiver's link: a button
/// press or movement for a diverted button.
fn handle_report(node: &mut OpenNode, report: &Report, input: &mut Input, news: &mut News) {
    let slot = report.device_index();
    let device = format!("{}/{slot}", node.short_name());
    let long_only = node.info.long_only();
    if let Some(w) = node.wheels.get_mut(&slot) {
        if let Some(turned) = w.report(report, input.runner.as_mut()) {
            // The kernel sees nothing of a diverted wheel, so light it up
            // in the app from here.
            if let Some(watch) = node.pointer.as_mut() {
                let thumb = turned == Turned::Thumb;
                news.buttons.extend(
                    watch
                        .turned(thumb, Instant::now())
                        .into_iter()
                        .map(|(cid, down)| (device.clone(), cid, down)),
                );
            }
            return;
        }
    }
    let Some(b) = node.buttons.get_mut(&slot) else {
        return;
    };
    let Some((edges, outputs)) = b.report(report) else {
        return;
    };
    for e in edges {
        news.buttons.push(match e {
            ButtonEdge::Pressed(cid) => (device.clone(), cid, true),
            ButtonEdge::Released(cid) => (device.clone(), cid, false),
        });
    }
    if outputs.is_empty() {
        return;
    }
    let mut dev = Device::new(&mut node.hidraw, slot).with_long_only(long_only);
    let lines = run_outputs(
        outputs,
        &mut dev,
        input.runner.as_mut(),
        &mut b.haptics,
        &mut news.ring,
    );
    for line in lines {
        println!("{device}: {line}");
    }
    node.pending.extend(dev.take_events());
}

/// Passes a pick or hover from the ring overlay to the mouse whose ring is
/// pinned open, and does what it asks.
fn pinned_ring(
    nodes: &mut BTreeMap<PathBuf, OpenNode>,
    input: &mut Input,
    news: &mut News,
    cmd: &Command,
) {
    for node in nodes.values_mut() {
        let long_only = node.info.long_only();
        let short = node.short_name();
        for (slot, b) in node.buttons.iter_mut() {
            if !b.ring_pinned() {
                continue;
            }
            let outputs = match cmd {
                Command::RingPick(pick) => {
                    match pick {
                        Some(i) => println!("{short}/{slot}: ring slot {i} clicked"),
                        None => println!("{short}/{slot}: ring closed with nothing picked"),
                    }
                    b.ring_pick(*pick)
                }
                Command::RingHover(s) => b.ring_hover(*s),
                _ => return,
            };
            let mut dev = Device::new(&mut node.hidraw, *slot).with_long_only(long_only);
            let lines = run_outputs(
                outputs,
                &mut dev,
                input.runner.as_mut(),
                &mut b.haptics,
                &mut news.ring,
            );
            for line in lines {
                println!("{short}/{slot}: {line}");
            }
            node.pending.extend(dev.take_events());
            // Only one ring is open at a time.
            return;
        }
    }
}

/// Plays a pattern once on every connected mouse, for the app's "Feel it
/// on your mouse". A mouse without a haptic motor logs why and stays quiet.
fn play_haptic(
    nodes: &mut BTreeMap<PathBuf, OpenNode>,
    input: &mut Input,
    news: &mut News,
    pattern: HapticPattern,
) {
    for node in nodes.values_mut() {
        let long_only = node.info.long_only();
        let short = node.short_name();
        for (slot, b) in node.buttons.iter_mut() {
            let mut dev = Device::new(&mut node.hidraw, *slot).with_long_only(long_only);
            let lines = run_outputs(
                vec![Output::Haptic(pattern)],
                &mut dev,
                input.runner.as_mut(),
                &mut b.haptics,
                &mut news.ring,
            );
            for line in lines {
                println!("{short}/{slot}: {line}");
            }
            node.pending.extend(dev.take_events());
        }
    }
}

/// Picks the profile again after the focus or the settings changed.
fn refresh_profile(shared: &Shared, news: &mut News) {
    let mut state = shared.lock();
    if state.update_active_profile() {
        println!("profile: {}", state.active.name);
        news.profile = true;
    }
}

/// After a link-up, the mouse can take a moment to answer.
fn apply_after_wake(node: &mut OpenNode, slot: u8, shared: &Shared, input: &mut Input) -> bool {
    for wait in WAKE_TRIES {
        thread::sleep(wait);
        if let Some(changed) = apply_to_slot(node, slot, shared, input, true) {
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
    /// Presses for the app to light up: device id, control id, pressed.
    /// Diverted buttons, plus clicks and wheel turns of a mouse connected
    /// directly.
    buttons: Vec<(String, u16, bool)>,
    /// Changes to the action ring overlay, in order.
    ring: Vec<RingSignal>,
}

impl News {
    fn send(self, bus: Option<&Bus>, shared: &Shared) {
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
        for (device, cid, pressed) in &self.buttons {
            bus.button_pressed(device, *cid, *pressed);
        }
        for signal in &self.ring {
            bus.ring(signal);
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
        recent_apps: Vec::new(),
        active: Default::default(),
        conflicts: Vec::new(),
    });
    update_conflicts(&shared);

    let (tx, commands): (_, Receiver<Command>) = mpsc::channel();
    if !once {
        // Desktop focus on X11 sessions; on Wayland the GNOME extension
        // reports it over D-Bus instead.
        crate::x11_focus::spawn(shared.clone(), tx.clone());
    }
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

    let mut input = Input {
        enabled: !once,
        runner: None,
        ring_closed: false,
    };
    if !once {
        match UinputSink::new() {
            Ok(sink) => input.runner = Some(Runner::new(sink)),
            Err(e) => {
                eprintln!("could not open /dev/uinput ({e}); buttons will keep their normal jobs");
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    eprintln!(
                        "for now, allow it with: sudo setfacl -m u:$USER:rw /dev/uinput \
                         (the packages will add a udev rule for this)"
                    );
                }
            }
        }
    }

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
                    for b in node.buttons.values_mut() {
                        input.release(b.forget());
                    }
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
                        let mut node = OpenNode::new(info, hidraw);
                        news.devices |= apply_to_node(&mut node, &shared, &mut input, true);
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
                refresh_profile(&shared, &mut news);
                for node in nodes.values_mut() {
                    news.devices |= apply_to_node(node, &shared, &mut input, false);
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
                    refresh_profile(&shared, &mut news);
                    for node in nodes.values_mut() {
                        news.devices |= apply_to_node(node, &shared, &mut input, false);
                    }
                }
                Command::FocusChanged => {
                    news.focus = true;
                    if !news.config {
                        refresh_profile(&shared, &mut news);
                        if news.profile {
                            retarget_buttons(&mut nodes, &shared, &mut input);
                        }
                    }
                }
                Command::RingPick(_) | Command::RingHover(_) => {
                    pinned_ring(&mut nodes, &mut input, &mut news, &cmd);
                }
                Command::PlayHaptic(p) => play_haptic(&mut nodes, &mut input, &mut news, p),
            }
        }

        if nodes.is_empty() {
            news.send(bus.as_ref(), &shared);
            thread::sleep(LISTEN);
            continue;
        }
        let mut gone = Vec::new();
        let wait = LISTEN / nodes.len().max(1) as u32;
        for (path, node) in nodes.iter_mut() {
            // Reports that came in while the service was waiting for a
            // reply go first, in order.
            for report in std::mem::take(&mut node.pending) {
                handle_report(node, &report, &mut input, &mut news);
            }
            // Wait briefly for the first report, then take every report
            // already queued, so fast movement during a gesture never
            // falls behind.
            let mut timeout = wait;
            loop {
                match node.hidraw.read(&mut buf, timeout) {
                    Ok(0) => break,
                    Ok(n) => match link::parse(&buf[..n]) {
                        Some(LinkEvent::Up { slot, .. }) if node.info.receiver.is_some() => {
                            news.devices |= apply_after_wake(node, slot, &shared, &mut input);
                        }
                        Some(LinkEvent::Down { slot }) => {
                            println!("{}: slot {slot} went to sleep or away", path.display());
                            news.devices |= shared
                                .lock()
                                .remove_devices(&format!("{}/{slot}", node.short_name()));
                            if let Some(mut b) = node.buttons.remove(&slot) {
                                input.release(b.forget());
                            }
                            node.wheels.remove(&slot);
                        }
                        Some(_) => {}
                        None => {
                            let touched = node
                                .pointer
                                .as_mut()
                                .and_then(|w| w.report(&buf[..n], Instant::now()));
                            if let Some(edges) = touched {
                                let device = node.direct_device();
                                news.buttons.extend(
                                    edges
                                        .into_iter()
                                        .map(|(cid, down)| (device.clone(), cid, down)),
                                );
                            } else if let Ok(report) = Report::parse(&buf[..n]) {
                                handle_report(node, &report, &mut input, &mut news);
                            }
                        }
                    },
                    Err(_) => {
                        gone.push(path.clone());
                        break;
                    }
                }
                timeout = Duration::ZERO;
            }
            // A wheel that stopped turning goes dark.
            let device = node.direct_device();
            if let Some(w) = node.pointer.as_mut() {
                news.buttons.extend(
                    w.settle(Instant::now())
                        .into_iter()
                        .map(|(cid, down)| (device.clone(), cid, down)),
                );
            }
        }
        for p in gone {
            if let Some(mut node) = nodes.remove(&p) {
                let device = node.direct_device();
                if let Some(w) = node.pointer.as_mut() {
                    news.buttons.extend(
                        w.release_all()
                            .into_iter()
                            .map(|(cid, down)| (device.clone(), cid, down)),
                    );
                }
                news.devices |= shared
                    .lock()
                    .remove_devices(&format!("{}/", node.short_name()));
                for b in node.buttons.values_mut() {
                    input.release(b.forget());
                }
            }
        }
        if std::mem::take(&mut input.ring_closed) {
            news.ring.push(RingSignal::Hide);
        }
        news.send(bus.as_ref(), &shared);
    }

    // A clean stop: give every button and wheel back and lift anything held.
    let config = shared.lock().config.clone();
    for node in nodes.values_mut() {
        let long_only = node.info.long_only();
        for (slot, w) in node.wheels.iter_mut() {
            if !w.any() {
                continue;
            }
            let mut dev = Device::new(&mut node.hidraw, *slot).with_long_only(long_only);
            for line in w.give_back(&mut dev, &config) {
                eprintln!("{}: {line}", node.info.dev_path.display());
            }
        }
        for (slot, b) in node.buttons.iter_mut() {
            input.release(b.forget_holds());
            let mut dev = Device::new(&mut node.hidraw, *slot).with_long_only(long_only);
            for line in b.give_back(&mut dev) {
                eprintln!("{}: {line}", node.info.dev_path.display());
            }
        }
    }
    if let Some(r) = input.runner.as_mut() {
        let _ = r.release_all();
    }
    if input.ring_closed {
        if let Some(bus) = bus.as_ref() {
            bus.ring(&RingSignal::Hide);
        }
    }
    if !once {
        println!("stopped");
    }
    ExitCode::SUCCESS
}
