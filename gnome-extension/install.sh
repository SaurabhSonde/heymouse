#!/usr/bin/env bash
# Installs the HeyMouse GNOME Shell extension for this user, in the format
# this GNOME Shell takes: GNOME 45 and newer load the source as it is;
# GNOME 42 to 44 get the older format, built from it by legacy.py.
# Run from anywhere; log out and back in afterwards.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
src="$here/heymouse@heymouse.app"
major=$(gnome-shell --version | grep -o '[0-9]*' | head -1)
if [ "$major" -lt 42 ]; then
    echo "HeyMouse needs GNOME Shell 42 or newer (Ubuntu 22.04 or newer); this is GNOME $major." >&2
    exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if [ "$major" -lt 45 ]; then
    python3 "$here/legacy.py" "$src" "$work/heymouse@heymouse.app"
    src="$work/heymouse@heymouse.app"
fi
gnome-extensions pack "$src" --extra-source=logic.js --extra-source=ring.js --force --out-dir="$work"
gnome-extensions install --force "$work/heymouse@heymouse.app.shell-extension.zip"
echo "Installed the HeyMouse extension for GNOME Shell $major."
echo "Log out and back in, then run: gnome-extensions enable heymouse@heymouse.app"
