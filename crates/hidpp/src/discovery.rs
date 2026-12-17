//! Finding Logitech HID++ nodes in sysfs.
//!
//! Every hidraw node has a folder at `/sys/class/hidraw/hidrawN/device` with
//! a `uevent` file (bus, vendor, product, name) and the raw
//! `report_descriptor`. We keep a node when:
//!
//! 1. the vendor is Logitech (`046d`),
//! 2. its report descriptor has HID++ reports (input report `0x10` of 6
//!    bytes or `0x11` of 19 bytes; the usage page differs between
//!    receivers and Bluetooth mice, so it is not checked), and
//! 3. it is not a child node that the `hid-logitech-dj` driver creates for
//!    each paired device. Those sit inside the receiver's own HID device
//!    folder; we talk to such devices through the receiver node instead, so
//!    each mouse is found once.
//!
//! This module only reads files, so it builds and tests on any OS.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::LOGITECH_VENDOR_ID;

/// How the node is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bus {
    Usb,
    Bluetooth,
    Other(u16),
}

impl Bus {
    fn from_code(code: u16) -> Bus {
        match code {
            0x0003 => Bus::Usb,
            0x0005 => Bus::Bluetooth,
            other => Bus::Other(other),
        }
    }
}

/// Known Logitech receivers. Devices behind these use slots 1 to 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReceiverKind {
    Bolt,
    Unifying,
    Nano,
    Lightspeed,
}

/// Receiver product IDs, from the public list Solaar keeps.
pub fn receiver_kind(product_id: u16) -> Option<ReceiverKind> {
    Some(match product_id {
        0xC548 => ReceiverKind::Bolt,
        0xC52B | 0xC532 => ReceiverKind::Unifying,
        0xC517 | 0xC518 | 0xC51A | 0xC51B | 0xC521 | 0xC525 | 0xC526 | 0xC52E | 0xC52F | 0xC531
        | 0xC534 | 0xC535 | 0xC537 | 0xC542 => ReceiverKind::Nano,
        0xC539 | 0xC53A | 0xC53F => ReceiverKind::Lightspeed,
        _ => return None,
    })
}

/// A HID++ capable node found in sysfs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidppNode {
    /// `/dev/hidrawN`.
    pub dev_path: PathBuf,
    pub bus: Bus,
    pub vendor_id: u16,
    pub product_id: u16,
    /// The name the kernel reports, for example "Logitech USB Receiver".
    pub name: String,
    pub receiver: Option<ReceiverKind>,
}

impl HidppNode {
    /// Device indexes to probe on this node: 1 to 6 on a receiver, `0xFF`
    /// for a mouse connected directly.
    pub fn device_indexes(&self) -> Vec<u8> {
        if self.receiver.is_some() {
            (1..=6).collect()
        } else {
            vec![crate::report::DIRECT_DEVICE_INDEX]
        }
    }

    /// Bluetooth mice only accept long reports.
    pub fn long_only(&self) -> bool {
        self.bus == Bus::Bluetooth
    }
}

/// Fields from a HID device's `uevent` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uevent {
    pub bus: u16,
    pub vendor_id: u16,
    pub product_id: u16,
    pub name: String,
}

/// Parses `HID_ID=0003:0000046D:0000C548` and `HID_NAME=...`.
pub fn parse_uevent(text: &str) -> Option<Uevent> {
    let mut id = None;
    let mut name = String::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("HID_ID=") {
            let mut parts = v.split(':');
            let bus = u16::from_str_radix(parts.next()?, 16).ok()?;
            let vendor = u32::from_str_radix(parts.next()?, 16).ok()?;
            let product = u32::from_str_radix(parts.next()?, 16).ok()?;
            id = Some((
                bus,
                u16::try_from(vendor).ok()?,
                u16::try_from(product).ok()?,
            ));
        } else if let Some(v) = line.strip_prefix("HID_NAME=") {
            name = v.to_string();
        }
    }
    let (bus, vendor_id, product_id) = id?;
    Some(Uevent {
        bus,
        vendor_id,
        product_id,
        name,
    })
}

/// True if a HID report descriptor has HID++ reports: an input report
/// `0x10` of 6 bytes (short) or `0x11` of 19 bytes (long), after the
/// report ID.
///
/// This is the same rule Solaar uses. It doesn't look at the usage page:
/// Bolt and Unifying receivers put HID++ on vendor page `0xFF00`, but
/// newer mice over Bluetooth (the MX Master 4 among them) use `0xFF43`,
/// and an earlier version of this check that wanted `0xFF00` missed them.
///
/// Walks the descriptor item by item instead of searching for byte
/// patterns, so data bytes that happen to look like items don't count.
pub fn descriptor_has_hidpp(desc: &[u8]) -> bool {
    let bits = input_report_bits(desc);
    let size = |id: u8| bits.iter().find(|(r, _)| *r == id).map(|(_, b)| *b);
    size(0x10) == Some(6 * 8) || size(0x11) == Some(19 * 8)
}

/// Total input bits for each report ID in a descriptor.
fn input_report_bits(desc: &[u8]) -> Vec<(u8, u32)> {
    #[derive(Clone, Copy, Default)]
    struct Globals {
        report_id: u8,
        report_size: u32,
        report_count: u32,
    }
    let mut g = Globals::default();
    let mut stack: Vec<Globals> = Vec::new();
    let mut out: Vec<(u8, u32)> = Vec::new();
    let mut i = 0;
    while i < desc.len() {
        let prefix = desc[i];
        if prefix == 0xFE {
            // Long item: next byte is the data size.
            let size = usize::from(*desc.get(i + 1).unwrap_or(&0));
            i += 3 + size;
            continue;
        }
        let size = match prefix & 0x03 {
            3 => 4,
            n => usize::from(n),
        };
        let tag = prefix & 0xFC;
        let data = desc.get(i + 1..i + 1 + size).unwrap_or(&[]);
        let value = data
            .iter()
            .rev()
            .fold(0u32, |acc, &b| (acc << 8) | u32::from(b));
        match tag {
            // Input (main item)
            0x80 => {
                let add = g.report_size.saturating_mul(g.report_count);
                match out.iter_mut().find(|(r, _)| *r == g.report_id) {
                    Some((_, b)) => *b = b.saturating_add(add),
                    None => out.push((g.report_id, add)),
                }
            }
            // Report Size, Report ID, Report Count (global items)
            0x74 => g.report_size = value,
            0x84 => g.report_id = u8::try_from(value).unwrap_or(0),
            0x94 => g.report_count = value,
            // Push and Pop
            0xA4 => stack.push(g),
            0xB4 => g = stack.pop().unwrap_or_default(),
            _ => {}
        }
        i += 1 + size;
    }
    out
}

/// True if a HID device folder name looks like `0003:046D:C548.0003`.
fn is_hid_device_name(name: &str) -> bool {
    let (ids, seq) = match name.split_once('.') {
        Some(p) => p,
        None => return false,
    };
    let parts: Vec<&str> = ids.split(':').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| p.len() == 4 && p.chars().all(|c| c.is_ascii_hexdigit()))
        && !seq.is_empty()
        && seq.chars().all(|c| c.is_ascii_hexdigit())
}

/// Why a Logitech hidraw node was not used. Shown by `heymouse-cli` when
/// nothing is found, so a missed device can be diagnosed from one command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skip {
    /// Not a Logitech device. Never reported.
    NotLogitech,
    /// A per-device node under a receiver; the receiver node is used.
    ReceiverChild,
    /// The report descriptor has no HID++ reports. Lists the input report
    /// IDs and their sizes in bytes, to compare with what HID++ needs.
    NoHidppReports(Vec<(u8, u32)>),
    /// A sysfs file could not be read.
    Unreadable(String),
}

impl std::fmt::Display for Skip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Skip::NotLogitech => write!(f, "not a Logitech device"),
            Skip::ReceiverChild => {
                write!(f, "belongs to a receiver; used through the receiver")
            }
            Skip::NoHidppReports(reports) => {
                write!(f, "no HID++ reports in its descriptor (input reports:")?;
                if reports.is_empty() {
                    write!(f, " none")?;
                }
                for (id, bytes) in reports {
                    write!(f, " 0x{id:02X}={bytes}B")?;
                }
                write!(f, ")")
            }
            Skip::Unreadable(what) => write!(f, "could not read {what}"),
        }
    }
}

/// Reads one `hidrawN` entry. `class_dir` is `/sys/class/hidraw/hidrawN`.
/// Returns `None` for nodes that are not Logitech HID++ nodes.
pub fn inspect_node(class_dir: &Path, dev_dir: &Path) -> Option<HidppNode> {
    classify_node(class_dir, dev_dir).ok()
}

/// Like [`inspect_node`], but says why a node was not used.
pub fn classify_node(class_dir: &Path, dev_dir: &Path) -> Result<HidppNode, Skip> {
    let node_name = class_dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Skip::Unreadable("node name".into()))?
        .to_string();
    let device = fs::canonicalize(class_dir.join("device"))
        .map_err(|_| Skip::Unreadable("device link".into()))?;

    let uevent = fs::read_to_string(device.join("uevent"))
        .ok()
        .and_then(|t| parse_uevent(&t))
        .ok_or_else(|| Skip::Unreadable("uevent".into()))?;
    if uevent.vendor_id != LOGITECH_VENDOR_ID {
        return Err(Skip::NotLogitech);
    }

    // Skip the per-device children that hid-logitech-dj creates under a
    // receiver: their parent folder is another HID device.
    if let Some(parent) = device
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
    {
        if is_hid_device_name(parent) {
            return Err(Skip::ReceiverChild);
        }
    }

    let desc = fs::read(device.join("report_descriptor"))
        .map_err(|_| Skip::Unreadable("report_descriptor".into()))?;
    if !descriptor_has_hidpp(&desc) {
        let reports = input_report_bits(&desc)
            .into_iter()
            .map(|(id, bits)| (id, bits / 8))
            .collect();
        return Err(Skip::NoHidppReports(reports));
    }
    let bus = Bus::from_code(uevent.bus);
    let receiver = if bus == Bus::Usb {
        // Unknown product IDs that call themselves a receiver are treated as
        // a generic nano receiver, so new models still get slot probing.
        receiver_kind(uevent.product_id).or_else(|| {
            uevent
                .name
                .to_ascii_lowercase()
                .contains("receiver")
                .then_some(ReceiverKind::Nano)
        })
    } else {
        None
    };
    Ok(HidppNode {
        dev_path: dev_dir.join(node_name),
        bus,
        vendor_id: uevent.vendor_id,
        product_id: uevent.product_id,
        name: uevent.name,
        receiver,
    })
}

/// Every Logitech hidraw node that [`scan_at`] did not use, with the
/// reason, as `(node path, uevent name, reason)`.
pub fn skipped_at(sys_class_hidraw: &Path, dev_dir: &Path) -> Vec<(PathBuf, String, Skip)> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(sys_class_hidraw) else {
        return out;
    };
    for entry in entries.flatten() {
        let class_dir = entry.path();
        if let Err(skip) = classify_node(&class_dir, dev_dir) {
            if skip == Skip::NotLogitech {
                continue;
            }
            let name = fs::read_to_string(class_dir.join("device/uevent"))
                .ok()
                .and_then(|t| parse_uevent(&t))
                .map(|u| u.name)
                .unwrap_or_default();
            out.push((dev_dir.join(entry.file_name()), name, skip));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Every Logitech hidraw node on this machine that was not used.
pub fn skipped() -> Vec<(PathBuf, String, Skip)> {
    skipped_at(Path::new("/sys/class/hidraw"), Path::new("/dev"))
}

/// Lists every Logitech HID++ node. `sys_class_hidraw` is normally
/// `/sys/class/hidraw` and `dev_dir` is `/dev`; tests pass a fake tree.
pub fn scan_at(sys_class_hidraw: &Path, dev_dir: &Path) -> io::Result<Vec<HidppNode>> {
    let mut out = Vec::new();
    let entries = match fs::read_dir(sys_class_hidraw) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e),
    };
    for entry in entries.flatten() {
        if let Some(node) = inspect_node(&entry.path(), dev_dir) {
            out.push(node);
        }
    }
    out.sort_by(|a, b| a.dev_path.cmp(&b.dev_path));
    Ok(out)
}

/// Lists every Logitech HID++ node on this machine.
pub fn scan() -> io::Result<Vec<HidppNode>> {
    scan_at(Path::new("/sys/class/hidraw"), Path::new("/dev"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trimmed Bolt receiver HID++ collection: usage page 0xFF00, report
    /// IDs 0x10 and 0x11.
    const HIDPP_DESC: &[u8] = &[
        0x06, 0x00, 0xFF, // Usage Page (Vendor 0xFF00)
        0x09, 0x01, // Usage (1)
        0xA1, 0x01, // Collection (Application)
        0x85, 0x10, // Report ID (0x10)
        0x75, 0x08, // Report Size (8)
        0x95, 0x06, // Report Count (6)
        0x15, 0x00, // Logical Minimum (0)
        0x26, 0xFF, 0x00, // Logical Maximum (255)
        0x09, 0x01, // Usage (1)
        0x81, 0x00, // Input
        0x09, 0x01, // Usage (1)
        0x91, 0x00, // Output
        0xC0, // End Collection
        0x06, 0x00, 0xFF, // Usage Page (Vendor 0xFF00)
        0x09, 0x02, // Usage (2)
        0xA1, 0x01, // Collection (Application)
        0x85, 0x11, // Report ID (0x11)
        0x75, 0x08, 0x95, 0x13, 0x09, 0x02, 0x81, 0x00, 0x09, 0x02, 0x91, 0x00, 0xC0,
    ];

    /// The HID++ part of a Bluetooth MX mouse: vendor page 0xFF43, long
    /// report 0x11 only. An earlier check wanted page 0xFF00 and missed it.
    const BT_DESC: &[u8] = &[
        0x06, 0x43, 0xFF, // Usage Page (Vendor 0xFF43)
        0x0A, 0x02, 0x02, // Usage (0x0202)
        0xA1, 0x01, // Collection (Application)
        0x85, 0x11, // Report ID (0x11)
        0x75, 0x08, // Report Size (8)
        0x95, 0x13, // Report Count (19)
        0x15, 0x00, // Logical Minimum (0)
        0x26, 0xFF, 0x00, // Logical Maximum (255)
        0x09, 0x02, // Usage (2)
        0x81, 0x00, // Input
        0x09, 0x02, // Usage (2)
        0x91, 0x00, // Output
        0xC0, // End Collection
    ];

    /// A plain mouse descriptor: generic desktop page, no HID++.
    const MOUSE_DESC: &[u8] = &[
        0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x85, 0x02, 0x09, 0x01, 0xA1, 0x00, 0x05, 0x09, 0x19,
        0x01, 0x29, 0x10, 0x81, 0x02, 0xC0, 0xC0,
    ];

    #[test]
    fn descriptor_check() {
        assert!(descriptor_has_hidpp(HIDPP_DESC));
        assert!(!descriptor_has_hidpp(MOUSE_DESC));
        // 0x85 0x11 hidden inside a data field must not count.
        assert!(!descriptor_has_hidpp(&[
            0x06, 0x00, 0xFF, 0x27, 0x85, 0x11, 0x00, 0x00
        ]));
        assert!(!descriptor_has_hidpp(&[]));
        // Bluetooth: page 0xFF43, only the long report.
        assert!(descriptor_has_hidpp(BT_DESC));
        // Report 0x11 with the wrong size is not HID++.
        assert!(!descriptor_has_hidpp(&[
            0x06, 0x43, 0xFF, 0xA1, 0x01, 0x85, 0x11, 0x75, 0x08, 0x95, 0x10, 0x81, 0x00, 0xC0
        ]));
        // Push/Pop restore the report size.
        assert!(descriptor_has_hidpp(&[
            0x85, 0x11, 0x75, 0x08, 0xA4, 0x75, 0x10, 0xB4, 0x95, 0x13, 0x81, 0x00
        ]));
    }

    #[test]
    fn skip_reasons_read_well() {
        assert_eq!(
            Skip::NoHidppReports(vec![(0x02, 8), (0x11, 16)]).to_string(),
            "no HID++ reports in its descriptor (input reports: 0x02=8B 0x11=16B)"
        );
        assert_eq!(input_report_bits(BT_DESC), vec![(0x11, 152)]);
    }

    #[test]
    fn uevent_parsing() {
        let u = parse_uevent(
            "DRIVER=logitech-djreceiver\nHID_ID=0003:0000046D:0000C548\nHID_NAME=Logitech USB Receiver\nHID_PHYS=usb-0000:00:14.0-2/input2\n",
        )
        .unwrap();
        assert_eq!(u.bus, 3);
        assert_eq!(u.vendor_id, 0x046D);
        assert_eq!(u.product_id, 0xC548);
        assert_eq!(u.name, "Logitech USB Receiver");
        assert_eq!(parse_uevent("HID_NAME=x\n"), None);
    }

    #[test]
    fn receivers() {
        assert_eq!(receiver_kind(0xC548), Some(ReceiverKind::Bolt));
        assert_eq!(receiver_kind(0xC52B), Some(ReceiverKind::Unifying));
        assert_eq!(receiver_kind(0xB034), None);
    }

    #[test]
    fn hid_device_names() {
        assert!(is_hid_device_name("0003:046D:C548.0003"));
        assert!(is_hid_device_name("0005:046D:B042.000A"));
        assert!(!is_hid_device_name("1-2:1.2"));
        assert!(!is_hid_device_name("usb1"));
    }

    /// Builds a fake sysfs tree like the real one:
    /// devices/.../<hid dev>/hidraw/hidrawN and class/hidraw/hidrawN -> that.
    #[cfg(unix)]
    fn fake_node(root: &Path, parent: &str, hid_dev: &str, node: &str, uevent: &str, desc: &[u8]) {
        let dev = root.join("devices").join(parent).join(hid_dev);
        fs::create_dir_all(dev.join("hidraw").join(node)).unwrap();
        fs::write(dev.join("uevent"), uevent).unwrap();
        fs::write(dev.join("report_descriptor"), desc).unwrap();
        let class = root.join("class/hidraw").join(node);
        fs::create_dir_all(&class).unwrap();
        std::os::unix::fs::symlink(&dev, class.join("device")).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn scan_finds_receiver_and_bluetooth_mouse_once() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        // Bolt receiver, HID++ interface.
        fake_node(
            root,
            "usb1/1-2/1-2:1.2",
            "0003:046D:C548.0003",
            "hidraw2",
            "HID_ID=0003:0000046D:0000C548\nHID_NAME=Logitech USB Receiver\n",
            HIDPP_DESC,
        );
        // Bolt receiver, plain mouse interface: no HID++.
        fake_node(
            root,
            "usb1/1-2/1-2:1.1",
            "0003:046D:C548.0002",
            "hidraw1",
            "HID_ID=0003:0000046D:0000C548\nHID_NAME=Logitech USB Receiver\n",
            MOUSE_DESC,
        );
        // DJ child for the paired mouse: lives inside the receiver's HID dev.
        fake_node(
            root,
            "usb1/1-2/1-2:1.2/0003:046D:C548.0003",
            "0003:046D:B034.0004",
            "hidraw5",
            "HID_ID=0003:0000046D:0000B034\nHID_NAME=Logitech MX Master 4\n",
            HIDPP_DESC,
        );
        // MX Master 4 over Bluetooth.
        fake_node(
            root,
            "bt/hci0/hci0:1",
            "0005:046D:B042.0007",
            "hidraw7",
            "HID_ID=0005:0000046D:0000B042\nHID_NAME=Logitech MX Master 4\n",
            BT_DESC,
        );
        // Not Logitech.
        fake_node(
            root,
            "usb1/1-3/1-3:1.0",
            "0003:1234:5678.0009",
            "hidraw9",
            "HID_ID=0003:00001234:00005678\nHID_NAME=Other\n",
            HIDPP_DESC,
        );

        let nodes = scan_at(&root.join("class/hidraw"), Path::new("/dev")).unwrap();
        assert_eq!(nodes.len(), 2, "{nodes:#?}");

        let receiver = &nodes[0];
        assert_eq!(receiver.dev_path, Path::new("/dev/hidraw2"));
        assert_eq!(receiver.receiver, Some(ReceiverKind::Bolt));
        assert_eq!(receiver.device_indexes(), vec![1, 2, 3, 4, 5, 6]);
        assert!(!receiver.long_only());

        let bt = &nodes[1];
        assert_eq!(bt.dev_path, Path::new("/dev/hidraw7"));
        assert_eq!(bt.bus, Bus::Bluetooth);
        assert_eq!(bt.receiver, None);
        assert_eq!(bt.device_indexes(), vec![0xFF]);
        assert!(bt.long_only());

        // The other Logitech nodes are explained; the non-Logitech one isn't.
        let skipped = skipped_at(&root.join("class/hidraw"), Path::new("/dev"));
        let reasons: Vec<_> = skipped
            .iter()
            .map(|(p, _, r)| (p.to_str().unwrap(), r.clone()))
            .collect();
        assert_eq!(
            reasons,
            vec![
                ("/dev/hidraw1", Skip::NoHidppReports(vec![(0x02, 0)])),
                ("/dev/hidraw5", Skip::ReceiverChild),
            ]
        );
    }

    #[test]
    fn scan_without_hidraw_is_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let nodes = scan_at(&tmp.path().join("missing"), Path::new("/dev")).unwrap();
        assert!(nodes.is_empty());
    }
}
