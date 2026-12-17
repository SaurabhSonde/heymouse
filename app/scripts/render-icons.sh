#!/usr/bin/env bash
# Renders the app icon's PNGs from its two drawings, each straight from the
# vector at its own size, so no size is a scaled copy of another:
#   icons/heymouse.svg        the full icon, 32 px and up (also installed
#                             as the scalable icon, which GNOME prefers)
#   icons/heymouse-small.svg  a simpler drawing with one bold motion line,
#                             for 16 to 24 px, where two thin lines blur
# Needs rsvg-convert (librsvg2-bin). Run from anywhere after changing either
# drawing, and commit the PNGs.
set -euo pipefail
icons=$(cd "$(dirname "$0")/../src-tauri/icons" && pwd)
for size in 16 22 24; do
    rsvg-convert -w "$size" -h "$size" "$icons/heymouse-small.svg" -o "$icons/${size}x${size}.png"
done
for size in 32 48 64 96 128 256; do
    rsvg-convert -w "$size" -h "$size" "$icons/heymouse.svg" -o "$icons/${size}x${size}.png"
done
rsvg-convert -w 512 -h 512 "$icons/heymouse.svg" -o "$icons/icon.png"
# The top bar icon: the small drawing, drawn at twice the top bar's size.
rsvg-convert -w 32 -h 32 "$icons/heymouse-small.svg" -o "$icons/tray.png"
