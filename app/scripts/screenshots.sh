#!/usr/bin/env bash
# Take screenshots of the real settings app (WebKitGTK) on a virtual display,
# for each service state and theme. Needs Xvfb, xcompmgr, ImageMagick and dbus.
# The compositor matters: without one a transparent window draws black.
#
#   app/scripts/screenshots.sh [out-dir]
#
# States: noservice (no HeyMouse service), empty (service, no mouse),
# connected (a stand-in MX Master 4). Themes: light and dark.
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
  esac
  gtk=Adwaita
  [ "$theme" = dark ] && gtk=Adwaita:dark
  GTK_THEME="$gtk" "$app" & pid=$!
  sleep "${SHOT_WAIT:-6}"
  import -window root "$file"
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
for state in ${STATES:-noservice empty connected}; do
  for theme in ${THEMES:-light dark}; do
    xvfb-run -a -s "-screen 0 1360x900x24" \
      dbus-run-session -- "$0" --one "$state" "$theme" "$out/$state-$theme.png" 2>/dev/null
    echo "$out/$state-$theme.png"
  done
done
