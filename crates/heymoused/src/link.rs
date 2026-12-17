//! Noticing when a mouse comes back.
//!
//! On a Bolt or Unifying receiver, the receiver sends a HID++ 1.0
//! "device connection" notification (sub id `0x41`) when a paired mouse
//! wakes up, switches back to this computer or comes into range, and
//! again when it goes away:
//!
//! | Byte | Meaning |
//! | --- | --- |
//! | 0 | `0x10`, short report |
//! | 1 | the mouse's slot, 1 to 6 |
//! | 2 | `0x41` |
//! | 3 | radio protocol (0 is not used) |
//! | 4 | flags; bit 6 set means the link is *down* |
//! | 5, 6 | wireless product id, low byte first |
//!
//! This layout is the one Solaar reads. Nothing is ever written to the
//! receiver to get these: the kernel's Logitech receiver driver already
//! turns them on.
//!
//! A mouse connected over Bluetooth shows up as a new hidraw node instead,
//! which the service notices by scanning.

/// A change in a receiver slot's link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkEvent {
    Up { slot: u8, product_id: u16 },
    Down { slot: u8 },
}

const DEVICE_CONNECTION: u8 = 0x41;

/// Reads a device connection notification, or `None` for anything else.
pub fn parse(report: &[u8]) -> Option<LinkEvent> {
    let &[0x10, slot, DEVICE_CONNECTION, protocol, flags, pid_lo, pid_hi, ..] = report else {
        return None;
    };
    if !(1..=6).contains(&slot) || protocol == 0 {
        return None;
    }
    if flags & 0x40 != 0 {
        Some(LinkEvent::Down { slot })
    } else {
        Some(LinkEvent::Up {
            slot,
            product_id: u16::from_le_bytes([pid_lo, pid_hi]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_and_down() {
        // Bolt (protocol 0x10), slot 2, link up.
        assert_eq!(
            parse(&[0x10, 0x02, 0x41, 0x10, 0x20, 0x42, 0xB0]),
            Some(LinkEvent::Up {
                slot: 2,
                product_id: 0xB042
            })
        );
        assert_eq!(
            parse(&[0x10, 0x02, 0x41, 0x10, 0x60, 0x42, 0xB0]),
            Some(LinkEvent::Down { slot: 2 })
        );
    }

    #[test]
    fn ignores_everything_else() {
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&[0x10, 0x02, 0x41, 0x10]), None);
        // Unknown protocol, slot out of range, another sub id, long report.
        assert_eq!(parse(&[0x10, 0x02, 0x41, 0x00, 0x20, 0x42, 0xB0]), None);
        assert_eq!(parse(&[0x10, 0xFF, 0x41, 0x10, 0x20, 0x42, 0xB0]), None);
        assert_eq!(parse(&[0x10, 0x02, 0x40, 0x10, 0x20, 0x42, 0xB0]), None);
        assert_eq!(parse(&[0x11, 0x02, 0x41, 0x10, 0x20, 0x42, 0xB0]), None);
    }
}
