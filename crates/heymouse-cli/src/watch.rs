//! `heymouse-cli watch`: divert the extra buttons of the first mouse found
//! and print what they do, so you can see remapping work on a real mouse.
//!
//! Left, right and middle click are left alone so the mouse stays usable.
//! Every diverted button is given back on Ctrl+C, after the time limit, or
//! on any error. If the process is killed hard, the mouse drops the
//! diversion by itself the next time it sleeps or reconnects, because
//! HeyMouse only uses temporary diversion.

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

const CLICKS: [u16; 3] = [0x0050, 0x0051, 0x0052];

pub fn run(seconds: u64) -> ExitCode {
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
            return watch(&mut dev, Duration::from_secs(seconds), &stop);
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

fn watch<T: Transport>(dev: &mut Device<T>, limit: Duration, stop: &AtomicBool) -> ExitCode {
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
            .filter(|c| c.flags.divertable() && !CLICKS.contains(&c.cid))
            .collect(),
        Err(e) => {
            eprintln!("could not list controls: {e}");
            return ExitCode::FAILURE;
        }
    };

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
                            ButtonEdge::Pressed(c) => {
                                moved = (0, 0);
                                println!("pressed  {}", label(c));
                            }
                            ButtonEdge::Released(c) => {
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
                    moved.0 += i32::from(dx);
                    moved.1 += i32::from(dy);
                }
                None => {}
            }
        }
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
