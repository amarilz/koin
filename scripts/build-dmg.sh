#!/bin/bash
set -euo pipefail

CI=true npm run tauri -- build --target universal-apple-darwin --bundles app,dmg \
  --config '{"bundle":{"macOS":{"signingIdentity":"-"}}}'

version=$(tr -d '[:space:]' < VERSION)
cd target/universal-apple-darwin/release/bundle/dmg
image="Koin_${version}_universal.dmg"
hdiutil verify "$image"
mount=$(mktemp -d)
hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$image"
trap 'hdiutil detach "$mount" && rmdir "$mount"' EXIT

app="$mount/Koin.app"
codesign --verify --deep --strict "$app"
architectures=$(lipo -archs "$app/Contents/MacOS/koin-desktop")
for arch in arm64 x86_64; do
  [[ " $architectures " == *" $arch "* ]] || { echo "Missing $arch" >&2; exit 1; }
done
test "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" = "$version"
