#!/bin/sh
# After HeyMouse is installed or upgraded (deb: "configure"; rpm: 1 or 2).
# Every step may fail quietly: in a container or chroot there is no udev
# or GNOME Shell, and the install must still succeed.

# The mouse and /dev/uinput, for the person at the computer.
modprobe uinput >/dev/null 2>&1 || true
if command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload-rules >/dev/null 2>&1 || true
    udevadm trigger --action=change --subsystem-match=hidraw >/dev/null 2>&1 || true
    udevadm trigger --action=change --subsystem-match=misc --sysname-match=uinput >/dev/null 2>&1 || true
fi

# The GNOME Shell extension, in the format this GNOME takes.
/usr/lib/heymouse/setup-extension >/dev/null 2>&1 || true

# systemd learns about the user service; each person turns it on for
# themselves (the settings app does it the first time it opens).
if command -v systemctl >/dev/null 2>&1; then
    systemctl daemon-reload >/dev/null 2>&1 || true
fi
exit 0
