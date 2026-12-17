//! Finding the mouse to work on. `watch`, `settings`, `set` and
//! `haptic-play` all go through [`first_mouse`], so they find a mouse the
//! same way `list` and `dump` see it, and say why when they don't.

use std::fmt::Write as _;
use std::path::PathBuf;

use hidpp::discovery::{self, HidppNode};
use hidpp::hidraw::Hidraw;
use hidpp::probe::{probe_slot_retrying, DeviceSummary, DIRECT_PROBE_TRIES, RETRY_PAUSE};

/// A mouse that answered, with its open node.
pub struct Mouse {
    pub hidraw: Hidraw,
    pub index: u8,
    pub long_only: bool,
    pub summary: DeviceSummary,
    pub path: PathBuf,
}

impl Mouse {
    pub fn name(&self) -> &str {
        self.summary.name.as_deref().unwrap_or("Mouse")
    }
}

/// The first mouse (or trackball) found. When there is none, prints what
/// was found instead and why each was passed over, and returns `None`.
pub fn first_mouse() -> Option<Mouse> {
    let nodes = match discovery::scan() {
        Ok(n) => n,
        Err(e) => {
            eprintln!("could not read /sys/class/hidraw: {e}");
            return None;
        }
    };
    let mut notes = String::new();
    for node in &nodes {
        if let Some(mouse) = try_node(node, &mut notes) {
            return Some(mouse);
        }
    }
    println!("No mouse found.");
    if nodes.is_empty() {
        println!("No Logitech HID++ devices at all. Run `heymouse-cli list` for details.");
    } else {
        print!("{notes}");
    }
    None
}

fn try_node(node: &HidppNode, notes: &mut String) -> Option<Mouse> {
    let where_ = format!("{} ({})", node.dev_path.display(), node.name);
    let mut hidraw = match Hidraw::open(&node.dev_path) {
        Ok(h) => h,
        Err(e) => {
            let _ = writeln!(notes, "  {where_}: can't open: {e}");
            return None;
        }
    };
    let tries = if node.receiver.is_some() {
        1
    } else {
        DIRECT_PROBE_TRIES
    };
    for index in node.device_indexes() {
        match probe_slot_retrying(&mut hidraw, index, node.long_only(), tries, RETRY_PAUSE) {
            Ok(Some(summary)) if summary.kind.is_some_and(|k| k.is_pointer()) => {
                return Some(Mouse {
                    hidraw,
                    index,
                    long_only: node.long_only(),
                    summary,
                    path: node.dev_path.clone(),
                });
            }
            Ok(Some(summary)) => {
                let what = summary
                    .kind
                    .map(|k| format!("{k:?}"))
                    .unwrap_or_else(|| "unknown type".into());
                let _ = writeln!(notes, "  {where_} slot {index}: {what}, not a mouse");
            }
            Ok(None) if node.receiver.is_none() => {
                let _ = writeln!(
                    notes,
                    "  {where_}: no answer after {tries} tries. Move the mouse to wake it, then run this again."
                );
            }
            Ok(None) => {}
            Err(e) => {
                let _ = writeln!(notes, "  {where_} slot {index}: error: {e}");
            }
        }
    }
    None
}
