#!/usr/bin/env bash
# Runs the extension in a real GNOME Shell with no screen (headless
# Wayland), with a fake HeyMouse service, and checks that:
#  - the focused app is reported over D-Bus,
#  - the ring draws, lights a slot, follows dark mode and closes.
# Screenshots go to $OUT (default ./ring-shots) for a look by eye.
#
# Needs: gnome-shell, gjs, zenity, dbus (Ubuntu: apt install gnome-shell
# zenity). Run from the repo root: gnome-extension/tests/headless.sh
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
ext="$here/../heymouse@heymouse.app"
OUT=${OUT:-$PWD/ring-shots}
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export HOME="$work/home" XDG_RUNTIME_DIR="$work/run" XDG_DATA_HOME="$work/data" XDG_CONFIG_HOME="$work/config"
mkdir -p "$HOME" "$XDG_DATA_HOME/gnome-shell/extensions" "$XDG_CONFIG_HOME"
mkdir -m 700 "$XDG_RUNTIME_DIR"
exts="$XDG_DATA_HOME/gnome-shell/extensions"
major=$(gnome-shell --version | grep -o '[0-9]*' | head -1)
if [ "$major" -lt 45 ]; then
    # GNOME 42 to 44 take the older extension format, built from the same
    # source.
    python3 "$here/../legacy.py" "$ext" "$exts/heymouse@heymouse.app"
    python3 "$here/../legacy.py" "$here/unsafe-mode@heymouse.test" "$exts/unsafe-mode@heymouse.test"
else
    cp -r "$ext" "$exts/"
    cp -r "$here/unsafe-mode@heymouse.test" "$exts/"
fi

# GNOME Shell needs a system bus. CI machines and desktops have one.
if [ ! -S /run/dbus/system_bus_socket ]; then
    echo "no system bus at /run/dbus/system_bus_socket; start one first" >&2
    exit 2
fi

exec dbus-run-session -- bash "$here/headless-inner.sh" "$here" "$OUT"
