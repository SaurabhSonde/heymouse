#!/bin/sh
# After HeyMouse is removed: the udev rule is gone, so udev rereads its rules.
if command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload-rules >/dev/null 2>&1 || true
fi
exit 0
