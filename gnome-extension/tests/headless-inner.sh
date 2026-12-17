#!/usr/bin/env bash
# The part of headless.sh that runs inside the private session bus.
set -euo pipefail
here=$1
OUT=$2
log=$XDG_RUNTIME_DIR/fake.log
shell_log=$XDG_RUNTIME_DIR/shell.log
pids=()
cleanup() { kill "${pids[@]}" 2>/dev/null || true; }
trap cleanup EXIT

fail() {
    echo "FAIL: $*" >&2
    echo "--- fake service" >&2; cat "$log" >&2 || true
    echo "--- shell (errors)" >&2; grep -iE "heymouse|error|critical" "$shell_log" | tail -30 >&2 || true
    exit 1
}
wait_for() { # seconds, command...
    local n=$(( $1 * 10 )); shift
    for _ in $(seq "$n"); do "$@" >/dev/null 2>&1 && return 0; sleep 0.1; done
    return 1
}

gsettings set org.gnome.shell disable-user-extensions false
gsettings set org.gnome.shell enabled-extensions "['heymouse@heymouse.app', 'unsafe-mode@heymouse.test']"
gsettings set org.gnome.desktop.interface color-scheme default

gjs -m "$here/fake-service.js" >"$log" 2>&1 & pids+=($!)
wait_for 5 grep -q owned "$log" || fail "fake service didn't start"

gnome-shell --headless --wayland --no-x11 --virtual-monitor 1280x800 >"$shell_log" 2>&1 & pids+=($!)
shell_up() { gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
    --method org.freedesktop.DBus.Properties.Get org.gnome.Shell ShellVersion; }
wait_for 30 shell_up || fail "GNOME Shell didn't start"

ext_state() { gdbus call --session --dest org.gnome.Shell.Extensions --object-path /org/gnome/Shell/Extensions \
    --method org.gnome.Shell.Extensions.GetExtensionInfo "$1" | grep -o "'state': <[0-9.]*>"; }
# State 1 is "enabled" (ACTIVE in 46+).
wait_for 10 sh -c "$(declare -f ext_state); ext_state heymouse@heymouse.app | grep -q '<1'" \
    || fail "extension not enabled: $(ext_state heymouse@heymouse.app)"
echo "ok: extension enabled on GNOME Shell $(shell_up | grep -o "'[0-9.]*'")"

# The empty desktop is reported first.
wait_for 5 grep -q '^focus gnome-shell ""' "$log" || fail "no focus report for the empty desktop"
echo "ok: empty desktop reported"

evaljs() {
    gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
        --method org.gnome.Shell.Eval "$1"
}
export WAYLAND_DISPLAY=wayland-0 GDK_BACKEND=wayland GTK_A11Y=none LIBGL_ALWAYS_SOFTWARE=1 GSK_RENDERER=cairo
if [ -z "${SKIP_WINDOW:-}" ]; then
zenity --info --text "HeyMouse test window" & pids+=($!)
# A headless shell doesn't always hand a new window the focus, so focus
# it once it's mapped, as a click would.
win_up() { evaljs "global.get_window_actors().length" | grep -q "'[1-9]"; }
wait_for 10 win_up || fail "zenity's window didn't appear"
evaljs "const w = global.get_window_actors()[0].meta_window; w.activate(global.get_current_time()); 'ok'" >/dev/null
wait_for 5 grep -qi '^focus gnome-shell ".*zenity' "$log" \
    || fail "zenity's focus wasn't reported; windows: $(evaljs "global.get_window_actors().map(a => a.meta_window.get_wm_class() + '/' + a.meta_window.has_focus()).join(' ')")"
echo "ok: focus reported as $(grep -i zenity "$log" | tail -1 | cut -d' ' -f3)"
else
    echo "skip: focus test with a window (SKIP_WINDOW set)"
fi

emit() {
    gdbus call --session --dest app.heymouse.Daemon1 --object-path /app/heymouse/Daemon1 \
        --method app.heymouse.Daemon1.Emit "$1" "$2" >/dev/null
}
shot() { # file: the ring and a margin round it
    local x y w
    IFS=, read -r _ _ x y w < <(ring_state | grep -o '"[^"]*"' | tr -d '"')
    local x0=$(( x > 60 ? x - 60 : 0 )) y0=$(( y > 20 ? y - 20 : 0 ))
    local x1=$(( x + w + 60 < 1280 ? x + w + 60 : 1280 )) y1=$(( y + w + 20 < 800 ? y + w + 20 : 800 ))
    local area=("$x0" "$y0" "$((x1 - x0))" "$((y1 - y0))")
    gdbus call --session --dest org.gnome.Shell.Screenshot --object-path /org/gnome/Shell/Screenshot \
        --method org.gnome.Shell.Screenshot.ScreenshotArea "${area[@]}" false "$OUT/$1" >/dev/null || fail "screenshot $1 refused"
    [ -s "$OUT/$1" ] || fail "no screenshot $1"
    echo "ok: $OUT/$1"
}
ring_state() {
    evaljs "const find = n => { if ((n.style_class || '') === 'heymouse-ring' || (n.style_class || '').startsWith('heymouse-ring ')) return n; for (const c of n.get_children()) { const f = find(c); if (f) return f; } return null; }; const a = find(global.stage); a ? [a.visible, a.opacity, a.x, a.y, a.width].join(',') : 'none'"
}

# Leave the overview the shell starts in, as a user would with Escape.
evaljs "const C = imports.gi.Clutter; const k = C.get_default_backend().get_default_seat().create_virtual_device(C.InputDeviceType.KEYBOARD_DEVICE); const t = global.get_current_time() * 1000; k.notify_keyval(t, C.KEY_Escape, C.KeyState.PRESSED); k.notify_keyval(t + 1000, C.KEY_Escape, C.KeyState.RELEASED); 'esc'" >/dev/null
sleep 0.8

# Put the pointer near the bottom-right corner, so the ring has to move
# to stay on screen.
evaljs "const C = imports.gi.Clutter; const d = C.get_default_backend().get_default_seat().create_virtual_device(C.InputDeviceType.POINTER_DEVICE); d.notify_absolute_motion(global.get_current_time() * 1000, 1200, 760); globalThis.hmPointer = d; 'moved'" >/dev/null

labels='[["Activities","Screenshot","Next workspace","Play / Pause","Mic mute","Copy","Paste",""]]'
emit ShowRing "$labels"
sleep 0.6
state=$(ring_state)
case "$state" in *"true,255,"*) ;; *) fail "ring not shown: $state" ;; esac
echo "ok: ring shown, kept on screen ($state)"
emit HighlightRingSlot '[2]'
sleep 0.4
shot ring-light.png

emit HideRing '[]'
sleep 0.6
case "$(ring_state)" in *"false,"*|*none*) echo "ok: ring closed" ;; *) fail "ring still up: $(ring_state)" ;; esac

gsettings set org.gnome.desktop.interface color-scheme prefer-dark
evaljs "globalThis.hmPointer.notify_absolute_motion(global.get_current_time() * 1000, 640, 400); 'moved'" >/dev/null
emit ShowRing "$labels"
emit HighlightRingSlot '[5]'
sleep 0.6
shot ring-dark.png
emit HideRing '[]'

# A tapped ring stays open: the pointer lights a slot, a click picks it.
centre() { # prints "cx cy" of the open ring
    local x y w
    IFS=, read -r _ _ x y w < <(ring_state | grep -o '"[^"]*"' | tr -d '"')
    echo "$(( x + w / 2 )) $(( y + w / 2 ))"
}
pointer_to() { evaljs "globalThis.hmPointer.notify_absolute_motion(global.get_current_time() * 1000, $1, $2); 'moved'" >/dev/null; }
click() {
    evaljs "const C = imports.gi.Clutter; const t = global.get_current_time() * 1000; globalThis.hmPointer.notify_button(t, C.BUTTON_PRIMARY, C.ButtonState.PRESSED); globalThis.hmPointer.notify_button(t + 20000, C.BUTTON_PRIMARY, C.ButtonState.RELEASED); 'click'" >/dev/null
}
key() { # keyval name, e.g. Escape
    evaljs "const C = imports.gi.Clutter; globalThis.hmKeys ??= C.get_default_backend().get_default_seat().create_virtual_device(C.InputDeviceType.KEYBOARD_DEVICE); const t = global.get_current_time() * 1000; hmKeys.notify_keyval(t, C.KEY_$1, C.KeyState.PRESSED); hmKeys.notify_keyval(t + 1000, C.KEY_$1, C.KeyState.RELEASED); 'key'" >/dev/null
}
picks() { grep -c '^pick ' "$log" || true; }
closed() { case "$(ring_state)" in *"false,"*|*none*) return 0 ;; *) return 1 ;; esac; }

pointer_to 640 400
emit ShowRing "$labels"
sleep 0.4
emit PinRing '[]'
sleep 0.3
read -r cx cy < <(centre)
pointer_to "$cx" "$cy"
sleep 0.3
shot ring-pinned-centre.png
# A real mouse moves by steps, not jumps: move like one.
evaljs "for (let i = 0; i < 12; i++) globalThis.hmPointer.notify_relative_motion(global.get_current_time() * 1000 + i * 8000, 10, 0); 'moved'" >/dev/null
wait_for 3 grep -q '^hover 2$' "$log" || fail "no hover reported for the right slot"
sleep 0.3
shot ring-pinned.png
cmp -s "$OUT/ring-pinned-centre.png" "$OUT/ring-pinned.png" && fail "the hovered slot didn't light up"
echo "ok: pinned ring lights the slot under the pointer"
click
wait_for 3 grep -q '^pick 2$' "$log" || fail "click on the right slot wasn't picked"
sleep 0.5
closed || fail "ring still up after a pick: $(ring_state)"
echo "ok: click picked slot 2 and closed the ring"

emit ShowRing "$labels"
sleep 0.4
emit PinRing '[]'
sleep 0.3
key Up
wait_for 3 grep -q '^hover 0$' "$log" || fail "Up didn't light the top slot"
key Escape
wait_for 3 grep -q '^pick -1$' "$log" || fail "Escape didn't close the ring with nothing picked"
sleep 0.5
closed || fail "ring still up after Escape"
echo "ok: keys light slots, Escape closes with nothing picked"

emit ShowRing "$labels"
sleep 0.4
emit PinRing '[]'
sleep 0.3
read -r cx cy < <(centre)
pointer_to "$cx" "$cy"
click
wait_for 3 sh -c "[ \$(grep -c '^pick -1$' '$log') -ge 2 ]" || fail "a click in the middle didn't close the ring"
sleep 0.5
closed || fail "ring still up after a click in the middle"
echo "ok: a click in the middle closes with nothing picked"

before=$(picks)
emit ShowRing "$labels"
sleep 0.4
emit PinRing '[]'
sleep 0.3
emit HideRing '[]'
sleep 0.6
closed || fail "pinned ring stayed up after HideRing"
[ "$(picks)" = "$before" ] || fail "HideRing on a pinned ring reported a pick"
# The pointer must be free again: a click now goes nowhere near the ring.
pointer_to 100 100
click
sleep 0.3
[ "$(picks)" = "$before" ] || fail "a click after the ring closed still reached it"
echo "ok: another press closes a pinned ring and frees the pointer"

# The service now sends ShowRing and PinRing together, on the press.
# Taking the pointer must not look like the user switched apps: the
# service would switch profile and close the ring the moment it opened.
focuses() { grep -c '^focus ' "$log" || true; }
cancels() { grep -c '^pick -1$' "$log" || true; }
focused() { evaljs "String(global.display.focus_window?.get_wm_class() ?? null)" | cut -d"'" -f2; }
pointer_to 640 400
fbefore=$(focuses)
cbefore=$(cancels)
echo "info: focus before the ring: $(focused)"
emit ShowRing "$labels"
emit PinRing '[]'
sleep 0.4
echo "info: focus while the ring is up: $(focused)"
closed && fail "the ring closed as it opened"
key Escape
wait_for 3 sh -c "[ \$(grep -c '^pick -1$' '$log') -gt $cbefore ]" || fail "Escape didn't close the ring"
sleep 0.8
echo "info: focus after the ring: $(focused)"
[ "$(focuses)" = "$fbefore" ] || fail "opening the ring reported a focus change: $(grep '^focus ' "$log" | tail -2 | tr '\n' ' ')"
if [ -z "${SKIP_WINDOW:-}" ]; then
    focused | grep -qi zenity || fail "the window didn't get the keyboard back after the ring"
    echo "ok: the window underneath has the keyboard again"
fi
echo "ok: opening and closing the ring reports no focus change"

# Swipe up opens the window overview, swipe down closes it, and a second
# swipe down does nothing.
# Eval answers JSON, so the value comes back quoted: strip the quotes.
overview() { evaljs "String(Main.overview.visible)" | cut -d"'" -f2 | tr -d '"'; }
# GNOME 50's headless shell can still be in its start-up overview here, so
# leave it first.
evaljs "Main.overview.hide(); 'hidden'" >/dev/null
wait_for 3 sh -c "$(declare -f evaljs overview); [ \$(overview) = false ]" || fail "the overview wouldn't close before the test"
emit Overview '[true]'
wait_for 3 sh -c "$(declare -f evaljs overview); [ \$(overview) = true ]" || fail "Overview(true) didn't open the overview"
echo "ok: the overview opens"
emit Overview '[true]'
sleep 0.4
[ "$(overview)" = true ] || fail "a second Overview(true) closed the overview"
emit Overview '[false]'
wait_for 3 sh -c "$(declare -f evaljs overview); [ \$(overview) = false ]" || fail "Overview(false) didn't close the overview"
emit Overview '[false]'
sleep 0.8
[ "$(overview)" = false ] || fail "a second Overview(false) opened the overview"
echo "ok: the overview closes, and closing it again does nothing"

# The ring must give up if the service vanishes mid-press.
emit ShowRing "$labels"
sleep 0.4
kill "${pids[0]}"
sleep 0.6
case "$(ring_state)" in *"false,"*|*none*) echo "ok: ring closed when the service went away" ;; *) fail "ring stayed up after the service left" ;; esac

grep -iE "JS ERROR|heymouse.*(error|exception)" "$shell_log" && fail "errors in the shell log"
echo "all good"
