# Working on HeyMouse

HeyMouse is a Linux app for Logitech mice. It has three parts:

| Part | Folder | What it does |
| --- | --- | --- |
| `hidpp` | `crates/hidpp` | The HID++ 2.0 protocol, with no device access of its own |
| `heymoused` | `crates/heymoused` | Background service that owns the mouse, runs as you, never as root |
| `heymouse-cli` | `crates/heymouse-cli` | Developer tools: list mice, dump their features |

The settings app (Tauri + React) and the desktop bridges come in later PRs.

## Build and test

You need Rust stable (install with [rustup](https://rustup.rs)).

```sh
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

CI runs the same four checks on every pull request.

## Testing with a real mouse (Ubuntu)

The cloud has no mouse, so logic is covered by unit tests and each PR says how to try it with a real one.
Reading the mouse needs access to its `/dev/hidraw*` node. The packages install a udev rule for that (see `packaging/README.md`). Without them, the quickest way is:

```sh
cargo build -p heymouse-cli
sudo ./target/debug/heymouse-cli list
```

Stop Solaar and logiops first (`pkill solaar`, `sudo systemctl stop logid`) so two programs don't fight over the mouse.

## Safety rules for device code

- Only send requests that Logitech's HID++ protocol defines for reading state or changing volatile settings.
- Never write firmware, never use the DFU features, never set the persistent bit on diverted controls.
- Every diverted control is undiverted on clean shutdown.
- Check a feature's version before using it, and do nothing on mice that don't report it.

## Pull requests

One PR per issue on the board. Each PR links its issue and says how to test it on Ubuntu.
