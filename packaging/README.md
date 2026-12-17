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

## Beta and stable

A version is a beta when it's below 1.0.0 (like `0.1.0`) or has a pre-release suffix (like `1.2.0-beta.1`). The version in `app/src-tauri/tauri.conf.json` decides it, so nothing is switched by hand:

| | Beta (`0.1.0`, `1.2.0-beta.1`) | Stable (`1.0.0`, `1.2.0`) |
| --- | --- | --- |
| App sidebar and Settings | "Beta" next to the version | version only |
| GitHub release from the tag | draft, marked as a pre-release, titled "HeyMouse 0.1.0 beta" | draft, normal release |

The flow:

1. **Now, before 1.0:** every release is a beta: `0.1.0`, then `0.2.0` and so on.
2. **Going stable:** set the version to `1.0.0`, merge, push the tag `v1.0.0`. The labels go away and the release is a normal one.
3. **New features after 1.0:** ship them as a beta first, `1.2.0-beta.1` (then `-beta.2` if needed), tagged `v1.2.0-beta.1`. When it's ready, release the same features as `1.2.0`.

Set the version in `app/src-tauri/tauri.conf.json`, `app/src-tauri/Cargo.toml`, `app/package.json` and the workspace `Cargo.toml`; the tag must match the first.

Package versions sort the right way, so a stable package replaces a beta: the `.rpm` writes `1.2.0~beta.1`, and `build.sh` rewrites the `.deb`'s `1.2.0-beta.1` to `1.2.0~beta.1` (with a hyphen dpkg would treat it as newer than `1.2.0`). Both package tools sort a `~` version before the plain one.

The rule lives in `app/src/lib/release.ts`, the "Draft release" step of `.github/workflows/packages.yml`, and the end of `packaging/build.sh`.

## What the install does

- **udev rule:** the person at the computer can use Logitech mice and receivers and `/dev/uinput` without root. It uses `uaccess`, so only the user of the active local session gets access.
- **GNOME Shell extension:** both formats are in the package, and the install script copies the one this GNOME takes: the older one for GNOME 42 to 44 (Ubuntu 22.04), the current one for 45 and newer. After a GNOME upgrade, run `sudo /usr/lib/heymouse/setup-extension` to switch. The app turns it on for each person the first time they open HeyMouse (it adds the extension to GNOME's `enabled-extensions` setting). On Wayland it starts after one log out and back in.
- **Service:** nothing starts at install. The settings app turns on "start at login" for each person the first time they open it, and Settings can turn it off again. The service also starts on its own when the app or the extension calls it.
