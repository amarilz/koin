#!/bin/bash
set -euo pipefail

cd "$(dirname "$0")/.."
if ! xcode-select -p >/dev/null 2>&1; then
  xcode-select --install
  echo "Run this script again after the Xcode Command Line Tools finish installing."
  exit 1
fi

if ! command -v node >/dev/null || ! command -v npm >/dev/null; then
  brew install node
fi

rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm ci
bash scripts/build-dmg.sh

version=$(tr -d '[:space:]' < VERSION)
open "target/universal-apple-darwin/release/bundle/dmg/Koin_${version}_universal.dmg"
