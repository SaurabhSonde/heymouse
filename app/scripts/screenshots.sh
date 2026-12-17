#!/usr/bin/env bash
# Take screenshots of the real settings app (WebKitGTK) on a virtual display,
# for each service state and theme. Needs Xvfb, xcompmgr, ImageMagick, dbus
# and xdotool (for SHOT_SIZE).
# The compositor matters: without one a transparent window draws black.
#
#   app/scripts/screenshots.sh [out-dir]
#
# States: noservice (no HeyMouse service), empty (service, no mouse),
# connected (a stand-in MX Master 4), pressed (the same, with its haptic
# panel held down). Themes: light and dark. SHOT_DO (see below) clicks
# through the window and takes shots along the way.
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
app="$here/src-tauri/target/debug/heymouse-app"
fake="$here/src-tauri/target/debug/examples/fake_daemon"

# Inside the virtual display and a private session bus: one screenshot.
if [ "${1:-}" = --one ]; then
  exec 2>"${SHOT_LOG:-/dev/null}"
  state="$2" theme="$3" file="$4"
  xcompmgr & sleep 0.5
  case "$state" in
    empty) "$fake" empty & sleep 1 ;;
    connected) "$fake" & sleep 1 ;;
    pressed) "$fake" press & sleep 1 ;;
  esac
  gtk=Adwaita
  [ "$theme" = dark ] && gtk=Adwaita:dark
  GTK_THEME="$gtk" "$app" & pid=$!
  sleep "${SHOT_WAIT:-6}"
  # SHOT_SIZE=960x640 shrinks the window first, to check small layouts.
  if [ -n "${SHOT_SIZE:-}" ]; then
    for w in $(xdotool search --name '^HeyMouse$'); do xdotool windowsize "$w" "${SHOT_SIZE%x*}" "${SHOT_SIZE#*x}"; done
    sleep 1.5
  fi
  if [ -n "${SHOT_DO:-}" ]; then
    # SHOT_DO drives the window like a person would, then takes shots:
    #   SHOT_DO='at 80 160; shot buttons; at 600 300; key ctrl+c; shot copied'
    # `at X Y` clicks at a point in the window, `key` presses keys, `type`
    # types text, `shot NAME` saves NAME.png next to the output file.
    win="$(xdotool search --name '^HeyMouse$' | head -1)"
    at() { xdotool mousemove --window "$win" "$1" "$2" click 1; sleep "${3:-0.8}"; }
    hover() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.5; }
    key() { xdotool key "$@"; sleep 0.6; }
    # drag X1 Y1 X2 Y2: press, move in steps, let go.
    drag() {
      xdotool mousemove --window "$win" "$1" "$2" mousedown 1; sleep 0.2
      for i in 1 2 3 4 5 6; do
        xdotool mousemove --window "$win" $(( $1 + ($3 - $1) * i / 6 )) $(( $2 + ($4 - $2) * i / 6 )); sleep 0.05
      done
      xdotool mouseup 1; sleep 0.8
    }
    # wheel X Y N: N clicks of the scroll wheel down at a point.
    wheel() { xdotool mousemove --window "$win" "$1" "$2" click --repeat "$3" 5; sleep 0.6; }
    type() { xdotool type --delay 40 "$1"; sleep 0.4; }
    shot() { import -window root "$(dirname "$file")/$1.png"; }
    eval "$SHOT_DO"
  else
    import -window root "$file"
  fi
  kill "$pid" 2>/dev/null || true
  kill $(jobs -p) 2>/dev/null || true
  exit 0
fi

out="$(realpath -m "${1:-$here/../app-shots}")"
mkdir -p "$out"
cd "$here"
[ -n "${SKIP_BUILD:-}" ] || {
  npm run build >/dev/null
  (cd src-tauri && cargo build -q --features custom-protocol && cargo build -q --example fake_daemon)
}
for state in ${STATES:-noservice empty connected pressed}; do
  for theme in ${THEMES:-light dark}; do
    xvfb-run -a -s "-screen 0 1360x900x24" \
      dbus-run-session -- "$0" --one "$state" "$theme" "$out/$state-$theme.png" 2>/dev/null
    echo "$out/$state-$theme.png"
  done
done
