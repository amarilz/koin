#!/usr/bin/env python3
"""Synchronize Cargo's package metadata with the shared VERSION file."""
from pathlib import Path
import re

root = Path(__file__).resolve().parents[1]
version = (root / "VERSION").read_text().strip()
if not re.fullmatch(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)", version):
    raise SystemExit(f"Invalid version in VERSION: {version}")

updates = {
    root / "Cargo.toml": r'(?m)(^\[package\]\nname = "koin"\nversion = ")[^"]+(")',
    root / "Cargo.lock": r'(?m)(^name = "koin"\nversion = ")[^"]+(")',
}
contents = {}
for path, pattern in updates.items():
    text, count = re.subn(pattern, lambda match: match[1] + version + match[2], path.read_text())
    if count != 1:
        raise SystemExit(f"Expected one Koin package version in {path.name}")
    contents[path] = text

for path, text in contents.items():
    if path.read_text() != text:
        path.write_text(text)
