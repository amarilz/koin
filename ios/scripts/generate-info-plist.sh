#!/bin/sh
set -eu

version="$(tr -d '[:space:]' < "$SCRIPT_INPUT_FILE_0")"
if ! printf '%s\n' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'; then
    echo "error: Invalid version in VERSION: $version" >&2
    exit 1
fi

cp "$SCRIPT_INPUT_FILE_1" "$SCRIPT_OUTPUT_FILE_0"
/usr/libexec/PlistBuddy -c "Add :CFBundleShortVersionString string $version" "$SCRIPT_OUTPUT_FILE_0"
