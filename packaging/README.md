# Packages

HeyMouse ships as one package, `.deb` for Ubuntu and Debian and `.rpm` for Fedora, holding:

| What | Where it goes |
| --- | --- |
| Settings app | `/usr/bin/heymouse`, with its menu entry and icon |
| Service | `/usr/bin/heymoused` |
| Command-line tool | `/usr/bin/heymouse-cli` |
| systemd user service | `/usr/lib/systemd/user/heymoused.service` |
| D-Bus activation | `/usr/share/dbus-1/services/app.heymouse.Daemon1.service` |
| udev rule | `/usr/lib/udev/rules.d/70-heymouse.rules` |
| uinput at boot | `/usr/lib/modules-load.d/heymouse.conf` |
| GNOME Shell extension | `/usr/share/gnome-shell/extensions/heymouse@heymouse.app` |

## Building

```sh
packaging/build.sh
```

The packages land in `target/packages/`. You need Rust, Node 22, python3 and the settings app's libraries (the "Settings app" job in `.github/workflows/ci.yml` lists them).

GitHub Actions (`.github/workflows/packages.yml`) builds them on Ubuntu 22.04, so they run on 22.04 and newer, then installs and removes each on clean Ubuntu 22.04, Ubuntu 24.04 and Fedora containers. Pushing a tag such as `v0.1.0` (it must match the version in `app/src-tauri/tauri.conf.json`) also puts both packages on a draft release to look over and publish.

## What the install does

- **udev rule:** the person at the computer can use Logitech mice and receivers and `/dev/uinput` without root. It uses `uaccess`, so only the user of the active local session gets access.
- **GNOME Shell extension:** both formats are in the package, and the install script copies the one this GNOME takes: the older one for GNOME 42 to 44 (Ubuntu 22.04), the current one for 45 and newer. After a GNOME upgrade, run `sudo /usr/lib/heymouse/setup-extension` to switch. The app turns it on for each person the first time they open HeyMouse (it adds the extension to GNOME's `enabled-extensions` setting). On Wayland it starts after one log out and back in.
- **Service:** nothing starts at install. The settings app turns on "start at login" for each person the first time they open it, and Settings can turn it off again. The service also starts on its own when the app or the extension calls it.
