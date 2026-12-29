#!/usr/bin/env bash
# Build deb + rpm + AppImage.
# Flatpak: flatpak-builder --force-clean build-dir flatpak/com.onemoreapp.omauninstaller.yml
set -euo pipefail
cd "$(dirname "$0")"
command -v cargo >/dev/null || { echo "cargo not found"; exit 1; }
cargo tauri --version >/dev/null 2>&1 || cargo install tauri-cli --version "^2" --locked
find src-tauri/icons -type f -exec chmod a+r {} +
export APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1
cargo tauri build --bundles deb,rpm,appimage
echo "done: deb/rpm/AppImage under the target release bundle dir"
