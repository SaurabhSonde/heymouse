#!/usr/bin/env bash
# Builds HeyMouse's .deb and .rpm: the service, the command-line tool, the
# settings app, the GNOME Shell extension (in both formats), the systemd
# user service, the D-Bus activation file and the udev rule, all in one
# package. Run from anywhere; the packages land in target/packages/.
#
# Needs: Rust, Node 22, python3, and the settings app's build libraries
# (see the "Settings app" job in .github/workflows/ci.yml).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
stage="$root/target/package-stage"
out="$root/target/packages"

echo "== service and command-line tool"
cargo build --release --locked --manifest-path "$root/Cargo.toml" -p heymoused -p heymouse-cli

echo "== staging"
rm -rf "$stage" "$out"
mkdir -p "$stage/gnome-extension/gnome-45" "$stage/gnome-extension/gnome-42" "$out"
install -m 755 "$root/target/release/heymoused" "$root/target/release/heymouse-cli" "$stage/"
cp -r "$root/gnome-extension/heymouse@heymouse.app" "$stage/gnome-extension/gnome-45/"
python3 "$root/gnome-extension/legacy.py" \
    "$root/gnome-extension/heymouse@heymouse.app" \
    "$stage/gnome-extension/gnome-42/heymouse@heymouse.app"

echo "== settings app and packages"
cd "$root/app"
[ -d node_modules ] || npm ci
rm -rf src-tauri/target/release/bundle
npx tauri build --config "$root/packaging/tauri.linux.json"

cp src-tauri/target/release/bundle/deb/*.deb src-tauri/target/release/bundle/rpm/*.rpm "$out/"

# A pre-release version such as 1.2.0-beta.1 has to sort before 1.2.0, so a
# stable package replaces the beta. The .rpm already writes 1.2.0~beta.1, but
# the .deb keeps the hyphen, which dpkg reads as a package revision and sorts
# after 1.2.0. Rewrite it with a tilde, as Debian does for pre-releases.
for deb in "$out"/*.deb; do
  version=$(dpkg-deb -f "$deb" Version)
  case "$version" in *-*) ;; *) continue ;; esac
  fixed=${version/-/\~}
  echo "== deb version $version -> $fixed"
  tmp=$(mktemp -d)
  dpkg-deb -R "$deb" "$tmp/pkg"
  sed -i "s/^Version: .*/Version: $fixed/" "$tmp/pkg/DEBIAN/control"
  dpkg-deb --root-owner-group -Zxz -b "$tmp/pkg" "$out/$(basename "${deb/_${version}_/_${fixed}_}")" >/dev/null
  rm "$deb"
  rm -r "$tmp"
done
echo "== done"
ls -l "$out"
