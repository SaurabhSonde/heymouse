# HeyMouse GNOME Shell extension

A small extension for GNOME Shell 42 to 50 (Ubuntu 22.04 and newer). It does two things for the HeyMouse service:

- **Tells it which app is in front**, so per-app profiles work on Wayland. GNOME doesn't let other programs ask, so the extension sends the focused app's id (like `org.gnome.Terminal.desktop`) over the session bus. Nothing else: no window titles, no contents.
- **Draws the action ring** at the pointer when the service asks, in the HeyMouse app's style, light or dark to match your desktop.
- **Keeps the ring open until you click.** Press the ring button and the ring stays up: move the pointer onto a slot and click it, or click Cancel in the middle, click outside the ring, press Escape or press the ring button again to close it. Letting go of the button never runs anything. Arrow keys and Tab light slots and Enter picks.

It only talks to `app.heymouse.Daemon1` and never starts the service itself. If the service isn't running it waits quietly.

## Install by hand

The HeyMouse packages will install it for you. To try it from the repo:

```sh
gnome-extension/install.sh
```

It picks the right format for your GNOME Shell. The HeyMouse app turns the extension on the first time it opens. To turn it on yourself instead, log out and back in (GNOME on Wayland only loads new extensions at login), then:

```sh
gnome-extensions enable heymouse@heymouse.app
```

## GNOME 42 to 44

GNOME 45 and newer load extensions as ES modules, which is how the source is written. GNOME 42 to 44 (Ubuntu 22.04 and 23.04) use the older format, so `legacy.py` builds that from the same source: `imports.gi.X` for `import X from 'gi://X'`, `var` for `export`, and `init()` for the `Extension` class. `install.sh` and the headless test run it for you on those versions.

## Tests

- `node --test gnome-extension/tests/logic.test.mjs`: the placement and label rules.
- `gnome-extension/tests/headless.sh`: starts a real GNOME Shell with no screen, a fake HeyMouse service and a test window, then checks focus reports and the ring, and saves screenshots to `ring-shots/`. Needs `gnome-shell`, `zenity`, `python3` and a system bus. CI runs it on GNOME 42, 45, 46 and 50.

`tests/unsafe-mode@heymouse.test` is a helper for that script only (it lets the script take screenshots). Never install it on a real desktop.
