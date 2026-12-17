# HeyMouse

HeyMouse is a Linux app for Logitech mice. Remap buttons and gestures, open an action ring, set up per-app profiles, and tune scrolling and haptics, on X11 and Wayland.

Works with Logitech mice. Not affiliated with Logitech.

> **Beta.** HeyMouse is in beta until 1.0.0, starting with 0.1.0. It works day to day, but expect rough edges, and please [open an issue](https://github.com/SaurabhSonde/heymouse/issues/new/choose) when something breaks. The app shows a "Beta" label next to its version. After 1.0, new features come as a beta first (like 1.2.0-beta.1), then as a stable release. See [packaging/README.md](packaging/README.md#beta-and-stable).

## What it does

- **Buttons:** give any button a shortcut, a click, a media key, a scroll or a command.
- **Gestures:** hold the gesture button and move the mouse up, down, left or right.
- **Action ring:** a ring of shortcuts that opens at the pointer.
- **Per-app profiles:** buttons that change with the app in front.
- **Scrolling and pointer:** SmartShift, ratchet or free spin, and pointer speed (DPI).
- **Haptics:** on mice that have it, like the MX Master 4.

## Supported systems

| | Supported |
| --- | --- |
| Ubuntu | 22.04 and newer |
| Fedora | 44 and newer |
| GNOME Shell | 42 to 50, on Wayland or X11 |
| Mice | Logitech mice that speak HID++ 2.0, over Bluetooth, Bolt or Unifying |

On other desktops, buttons, gestures and scrolling still work. The action ring needs GNOME Shell, and per-app profiles need GNOME Shell on Wayland (on X11 they work on any desktop).

## Install

Download the `.deb` (Ubuntu) or `.rpm` (Fedora) from the [latest release](https://github.com/SaurabhSonde/heymouse/releases), then:

```sh
# Ubuntu
sudo apt install ./heymouse_*.deb

# Fedora
sudo dnf install ./heymouse-*.rpm
```

Open HeyMouse from the app menu. The first time, it turns on its GNOME Shell extension; log out and back in once so GNOME loads it. If Solaar or logiops is running, quit it, because two programs can't drive the mouse at once.

## Build from source

You need:

- Rust stable from [rustup](https://rustup.rs) (the repo pins the stable channel in `rust-toolchain.toml`)
- Node 22 and npm
- On Ubuntu, the settings app's libraries:

  ```sh
  sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev libssl-dev libayatana-appindicator3-dev
  ```

Then:

```sh
git clone https://github.com/SaurabhSonde/heymouse
cd heymouse

# Service and tools
cargo build --workspace

# Settings app
cd app
npm ci
npm run tauri dev
```

To run it against a real mouse without installing the package, see [CONTRIBUTING.md](CONTRIBUTING.md#run-it-against-a-real-mouse). To build the `.deb` and `.rpm` yourself, run `packaging/build.sh` (details in [packaging/README.md](packaging/README.md)).

## How it fits together

| Part | Folder | What it does |
| --- | --- | --- |
| `hidpp` | `crates/hidpp` | The Logitech HID++ 2.0 protocol, with no device access of its own |
| `heymoused` | `crates/heymoused` | Background service that owns the mouse; runs as you, never as root |
| `heymouse-actions` | `crates/heymouse-actions` | What a button does: shortcuts, clicks, scrolling, media keys and commands |
| `heymouse-config` | `crates/heymouse-config` | The settings file: schema, defaults, loading and saving |
| `heymouse-cli` | `crates/heymouse-cli` | Developer tools: list mice, dump HID++ features, try actions |
| Settings app | `app` | Tauri 2 with React, TypeScript, Tailwind and shadcn/ui |
| GNOME Shell extension | `gnome-extension` | Reports the focused app and draws the action ring |
| Packages | `packaging` | `.deb` and `.rpm`, udev rule, systemd user service |
| Website | `site` | The heymouse.app landing page |

The app talks to the service over the session D-Bus (`app.heymouse.Daemon1`). The service reads the mouse through `/dev/hidraw*` and sends key presses through a virtual input device (`/dev/uinput`). A udev rule gives the signed-in user access to both, so nothing runs as root.

## Contributing

Bug reports, ideas and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md), and see [STYLE.md](STYLE.md) for how the code is written. Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md). To report a security problem, follow [SECURITY.md](SECURITY.md) instead of opening an issue.

Progress is tracked in [issues](https://github.com/SaurabhSonde/heymouse/issues) and [milestones](https://github.com/SaurabhSonde/heymouse/milestones).

## License

Copyright (C) 2026 Saurabh Rajendra Sonde.

HeyMouse is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License, version 3, as published by the Free Software Foundation. It is distributed in the hope that it will be useful, but without any warranty; see the [LICENSE](LICENSE) file for details.

Logitech, MX Master and the other Logitech names are trademarks of Logitech. HeyMouse is an independent project and is not made, endorsed or supported by Logitech.
