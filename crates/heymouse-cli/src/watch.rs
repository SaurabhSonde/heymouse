//! `heymouse-cli watch`: divert the extra buttons of the first mouse found
//! and print what they do, so you can see remapping work on a real mouse.
//! With `--map`, mapped buttons also carry out their action through the
//! virtual keyboard and mouse.
//!
//! Left, right and middle click are left alone so the mouse stays usable.
//! Every diverted button is given back on Ctrl+C, when the terminal is
//! closed, on `kill`, after the time limit, or on any error. Ctrl+Z can't
//! pause it (see [`heymouse_actions::keep_running_when_paused`]), because a
//! paused process would keep its keys held down. If the process is killed
//! hard, the mouse drops the diversion by itself the next time it sleeps or
//! reconnects, because HeyMouse only uses temporary diversion.

use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hidpp::discovery;
use hidpp::feature_ids::REPROG_CONTROLS_V4;
use hidpp::features::reprog_controls::{
    control_name, ButtonEdge, ControlEvent, ControlInfo, HeldTracker,
};
use hidpp::hidraw::Hidraw;
use hidpp::probe::probe_slot;
use hidpp::{Device, Report, Transport};

use heymouse_actions::{
    spawn_command, Action, Effect, Gesture, GestureActions, GestureSettings, GestureTracker,
    Runner, SwipeDirection, UinputSink,
};

use crate::{WatchPlan, GESTURE_CID};

const CLICKS: [u16; 3] = [0x0050, 0x0051, 0x0052];

/// Opens the virtual keyboard and mouse, explaining the usual failure.
fn open_sink() -> Option<UinputSink> {
    match UinputSink::new() {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("could not open /dev/uinput: {e}");
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                eprintln!("run with sudo for now; the packages will add a udev rule for this");
            }
            None
        }
    }
}

/// `heymouse-cli try ACTION`: does one action, with no mouse involved.
pub fn try_action(action: &Action) -> ExitCode {
    let Some(sink) = open_sink() else {
        return ExitCode::FAILURE;
    };
    let mut runner = Runner::new(sink);
    // The desktop needs a moment to notice a new input device before it
    // listens to it.
    println!("Doing {action} in 1 second...");
    std::thread::sleep(Duration::from_secs(1));
    let result = runner.tap(action);
    let code = match result {
        Ok(effect) => {
            handle_effect(effect);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("could not send it: {e}");
            ExitCode::FAILURE
        }
    };
    // Give the desktop time to read the events before the device goes away.
    std::thread::sleep(Duration::from_millis(300));
    code
}

fn handle_effect(effect: Option<Effect>) {
    match effect {
        None => {}
        Some(Effect::Run(cmd)) => match spawn_command(&cmd) {
            Ok(()) => println!("  ran: {cmd}"),
            Err(e) => eprintln!("  could not run \"{cmd}\": {e}"),
        },
        Some(Effect::SwitchProfile(p)) => {
            println!("  would switch to profile \"{p}\" (profiles come later)")
        }
        Some(Effect::OpenRing) => println!("  would open the action ring (the ring comes later)"),
    }
}

pub fn run(plan: WatchPlan) -> ExitCode {
    let WatchPlan {
        seconds,
        maps,
        gestures,
    } = plan;
    let stop = Arc::new(AtomicBool::new(false));
    {
        let stop = stop.clone();
        if let Err(e) = ctrlc::set_handler(move || stop.store(true, Ordering::SeqCst)) {
            eprintln!("could not catch Ctrl+C: {e}");
            return ExitCode::FAILURE;
        }
    }

    let nodes = match discovery::scan() {
        Ok(n) => n,
        Err(e) => {
            eprintln!("could not read /sys/class/hidraw: {e}");
            return ExitCode::FAILURE;
        }
    };
    for node in &nodes {
        let mut hidraw = match Hidraw::open(&node.dev_path) {
            Ok(h) => h,
            Err(e) => {
                eprintln!("can't open {}: {e}", node.dev_path.display());
                continue;
            }
        };
        for index in node.device_indexes() {
            let Ok(Some(summary)) = probe_slot(&mut hidraw, index, node.long_only()) else {
                continue;
            };
            if !summary.kind.is_some_and(|k| k.is_pointer()) {
                continue;
            }
            println!(
                "Watching {} on {} for {seconds} s. Press the extra buttons. Ctrl+C to stop.",
                summary.name.as_deref().unwrap_or("mouse"),
                node.dev_path.display()
            );
            let mut dev = Device::new(&mut hidraw, index).with_long_only(node.long_only());
            let runner = if maps.is_empty() && gestures.is_none() {
                None
            } else {
                match open_sink() {
                    Some(sink) => Some(Runner::new(sink)),
                    None => return ExitCode::FAILURE,
                }
            };
            if let Some(g) = &gestures {
                println!("Gesture button: hold it and move, or tap it.");
                for (name, gesture) in [
                    ("tap", Gesture::Tap),
                    ("up", Gesture::Swipe(SwipeDirection::Up)),
                    ("down", Gesture::Swipe(SwipeDirection::Down)),
                    ("left", Gesture::Swipe(SwipeDirection::Left)),
                    ("right", Gesture::Swipe(SwipeDirection::Right)),
                ] {
                    println!("  {name:<5} -> {}", g.for_gesture(gesture));
                }
            }
            return watch(
                &mut dev,
                Duration::from_secs(seconds),
                &stop,
                &maps,
                gestures.as_ref(),
                runner,
            );
        }
    }
    println!("No mouse found. Run `heymouse-cli list` to check.");
    ExitCode::FAILURE
}

fn label(cid: u16) -> String {
    match control_name(cid) {
        Some(name) => format!("{name} ({cid:#06x})"),
        None => format!("control {cid:#06x}"),
    }
}

fn watch<T: Transport>(
    dev: &mut Device<T>,
    limit: Duration,
    stop: &AtomicBool,
    maps: &[(u16, Action)],
    gestures: Option<&GestureActions>,
    mut runner: Option<Runner<UinputSink>>,
) -> ExitCode {
    let mut gesture = GestureTracker::new(GestureSettings::default());
    // Does what a finished gesture is mapped to.
    let perform = |g: Gesture, runner: &mut Option<Runner<UinputSink>>| {
        let (Some(actions), Some(r)) = (gestures, runner.as_mut()) else {
            return;
        };
        let action = actions.for_gesture(g);
        println!("gesture  {g:?}  -> {action}");
        match r.tap(action) {
            Ok(effect) => handle_effect(effect),
            Err(e) => eprintln!("  could not send it: {e}"),
        }
    };
    let feature_index = match dev.feature(REPROG_CONTROLS_V4) {
        Ok(Some(info)) => info.index,
        Ok(None) => {
            println!("This mouse has no reprogrammable controls.");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("could not look up 0x1B04: {e}");
            return ExitCode::FAILURE;
        }
    };
    let controls: Vec<ControlInfo> = match dev.controls() {
        Ok(c) => c
            .into_iter()
            .filter(|c| {
                c.flags.divertable()
                    && (!CLICKS.contains(&c.cid) || maps.iter().any(|(m, _)| *m == c.cid))
            })
            .collect(),
        Err(e) => {
            eprintln!("could not list controls: {e}");
            return ExitCode::FAILURE;
        }
    };

    for (cid, _) in maps {
        if !controls.iter().any(|c| c.cid == *cid) {
            println!("  this mouse has no remappable {}", label(*cid));
        }
    }

    let mut diverted = Vec::new();
    for c in &controls {
        match dev.set_divert(c, true, c.flags.raw_xy()) {
            Ok(()) => {
                println!("  diverted {}", label(c.cid));
                diverted.push(*c);
            }
            Err(e) => println!("  could not divert {}: {e}", label(c.cid)),
        }
    }

    let mut tracker = HeldTracker::new();
    let mut moved = (0i32, 0i32);
    let deadline = Instant::now() + limit;
    let mut buf = [0u8; 64];
    let mut result = ExitCode::SUCCESS;
    // The events the device queued while we were setting up come first.
    let mut pending: Vec<Report> = dev.take_events();
    while !stop.load(Ordering::SeqCst) && Instant::now() < deadline {
        if pending.is_empty() {
            match dev
                .transport_mut()
                .read(&mut buf, Duration::from_millis(200))
            {
                Ok(0) => continue,
                Ok(n) => {
                    if let Ok(r) = Report::parse(&buf[..n]) {
                        if r.device_index() == dev.index() {
                            pending.push(r);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("read failed: {e}");
                    result = ExitCode::FAILURE;
                    break;
                }
            }
        }
        for report in pending.drain(..) {
            match ControlEvent::parse(&report, feature_index) {
                Some(ControlEvent::Held(snapshot)) => {
                    for edge in tracker.update(snapshot) {
                        match edge {
                            ButtonEdge::Pressed(c) if c == GESTURE_CID && gestures.is_some() => {
                                gesture.press();
                            }
                            ButtonEdge::Released(c) if c == GESTURE_CID && gestures.is_some() => {
                                if let Some(g) = gesture.release() {
                                    perform(g, &mut runner);
                                }
                            }
                            ButtonEdge::Pressed(c) => {
                                moved = (0, 0);
                                let action = maps.iter().find(|(m, _)| *m == c).map(|(_, a)| a);
                                match (action, runner.as_mut()) {
                                    (Some(a), Some(r)) => {
                                        println!("pressed  {}  -> {a}", label(c));
                                        match r.press(c, a) {
                                            Ok(effect) => handle_effect(effect),
                                            Err(e) => eprintln!("  could not send it: {e}"),
                                        }
                                    }
                                    _ => println!("pressed  {}", label(c)),
                                }
                            }
                            ButtonEdge::Released(c) => {
                                if let Some(r) = runner.as_mut() {
                                    if let Err(e) = r.release(c) {
                                        eprintln!("  could not release it: {e}");
                                    }
                                }
                                println!(
                                    "released {}   (moved dx {}, dy {} while held)",
                                    label(c),
                                    moved.0,
                                    moved.1
                                );
                            }
                        }
                    }
                }
                Some(ControlEvent::RawXy { dx, dy }) => {
                    if let Some(g) = gesture.motion(dx, dy) {
                        perform(g, &mut runner);
                    }
                    moved.0 += i32::from(dx);
                    moved.1 += i32::from(dy);
                }
                None => {}
            }
        }
    }

    gesture.cancel();
    if let Some(r) = runner.as_mut() {
        if let Err(e) = r.release_all() {
            eprintln!("could not release held keys: {e}");
        }
    }
    if heymouse_actions::ctrl_z_was_ignored() {
        println!("A Ctrl+Z reached HeyMouse and was ignored, so no key was left held.");
    }
    println!("Giving the buttons back...");
    for c in &diverted {
        if let Err(e) = dev.set_divert(c, false, false) {
            eprintln!("  could not undivert {}: {e}", label(c.cid));
            eprintln!("  it goes back to normal when the mouse sleeps or reconnects");
            result = ExitCode::FAILURE;
        }
    }
    result
}
