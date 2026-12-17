# Contributing to HeyMouse

Thanks for helping. This page covers how to report a problem, set up the code, and get a pull request merged. How the code itself is written is in [STYLE.md](STYLE.md).

## Reporting a bug or asking for a feature

Use the [issue forms](https://github.com/SaurabhSonde/heymouse/issues/new/choose). For a bug, the form asks for your mouse, how it's connected, your distribution, GNOME Shell version and session type, because most mouse bugs depend on those. The output of `heymouse-cli list` helps a lot.

Security problems go through [SECURITY.md](SECURITY.md), not a public issue.

## Where to start

- Issues labelled `good first issue` are small and well described.
- Comment on an issue before you start on it, so two people don't do the same work.
- For anything bigger than a bug fix, open an issue first and agree on the approach.

## Set up

You need Rust stable (from [rustup](https://rustup.rs)) and Node 22. The settings app also needs the WebKitGTK libraries:

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev libssl-dev libayatana-appindicator3-dev
```

On Fedora:

```sh
sudo dnf install webkit2gtk4.1-devel gtk3-devel librsvg2-devel libxdo-devel openssl-devel libappindicator-gtk3-devel
```

## The checks CI runs

Run the ones for the parts you touched before you push. CI runs all of them on every pull request, and a pull request merges only when they pass.

**Service, protocol and tools** (repo root):

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

**Settings app** (`app/`):

```sh
npm ci
npm run build          # type check and build the front end
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

**GNOME Shell extension:**

```sh
node --test gnome-extension/tests/logic.test.mjs
gnome-extension/tests/headless.sh   # needs gnome-shell, zenity, python3 and a system bus
```

**Website** (`site/`):

```sh
npm ci
npm run build
```

## Run it against a real mouse

The cloud CI has no mouse, so logic is covered by unit tests, and each pull request says how to try it with a real one.

1. Quit Solaar and logiops first (`pkill solaar`, `sudo systemctl stop logid`), so two programs don't fight over the mouse.
2. Give your user access to the mouse and to `/dev/uinput`. The packages do this with a udev rule; from the repo:

   ```sh
   sudo cp packaging/udev/70-heymouse.rules /usr/lib/udev/rules.d/
   sudo modprobe uinput
   sudo udevadm control --reload && sudo udevadm trigger
   ```

3. See that HeyMouse finds the mouse:

   ```sh
   cargo run -p heymouse-cli -- list
   ```

4. Run the service in one terminal and the settings app in another:

   ```sh
   cargo run -p heymoused
   cd app && npm run tauri dev
   ```

5. On GNOME, install the extension with `gnome-extension/install.sh`, then log out and back in so GNOME loads it.

## Safety rules for device code

HeyMouse talks to real hardware, so these rules are firm:

- Only send requests that Logitech's HID++ protocol defines for reading state or changing volatile settings.
- Never write firmware, never use the DFU features, and never set the persistent bit on diverted controls.
- Undivert every diverted control on clean shutdown.
- Check a feature's version before using it, and do nothing on mice that don't report it.
- The service runs as the signed-in user. Nothing in HeyMouse runs as root.

## Pull requests

- One pull request per issue or change. Small pull requests get reviewed faster.
- Branch from `main` and name the branch after the change, like `fix/scroll-reset` or `feat/haptics-presets`.
- Write the title as what the change does for someone using HeyMouse, like "Keep the scroll mode after a reconnect".
- In the description, link the issue with `Closes #123`, say what changed, and give steps to test it on Ubuntu. For anything you can see, add before and after screenshots in light and dark mode.
- Add or update tests with the change.
- `main` is protected: changes go in through pull requests, the CI checks must pass, and the maintainer merges with squash.

## License of contributions

HeyMouse is licensed under the [GNU General Public License, version 3](LICENSE). By opening a pull request, you agree that your contribution is licensed under the same terms.
