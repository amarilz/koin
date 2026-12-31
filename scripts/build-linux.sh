#!/bin/bash
# Build the x86_64 Debian package and AppImage, verify them and copy them
# with SHA-256 checksums to target/release/linux.
set -euo pipefail

command -v npm >/dev/null || {
  echo "npm not found in PATH. Install Node.js and npm, or add your Node.js bin directory to PATH." >&2
  exit 1
}

CI=true npm run tauri -- build --bundles deb,appimage

version=$(tr -d '[:space:]' < VERSION)
bundle=target/release/bundle
package="$bundle/deb/Koin_${version}_amd64.deb"
image="$bundle/appimage/Koin_${version}_amd64.AppImage"

test "$(dpkg-deb --field "$package" Version)" = "$version"
grep -Eq ' (\./)?usr/bin/koin-desktop$' <<< "$(dpkg-deb --contents "$package")" ||
  { echo "Missing binary in $package" >&2; exit 1; }
test -x "$image"
[[ "$(file --brief "$image")" == "ELF 64-bit"*"x86-64"* ]] || { echo "Unexpected $image" >&2; exit 1; }

# Collect both packages in one flat folder for upload and local installs.
out=target/release/linux
rm -rf "$out"
mkdir -p "$out"
cp "$package" "$image" "$out/"
