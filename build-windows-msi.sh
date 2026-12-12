#!/usr/bin/env bash

# Builds target/universal-pc-windows-msvc/release/Browsers_x64.msi and Browsers_arm64.msi, unsigned,
# next to the other Windows release files from build-windows.sh.
# Run on Windows in Git Bash, packaging only uses what comes with Windows.

# exit when any command fails
set -e

target_dir='target/universal-pc-windows-msvc/release'

version=$(sed -n 's/^version = "\([0-9]*\.[0-9]*\.[0-9]*\).*"/\1/p' Cargo.toml | head -n 1)

package_arch() {
  local rust_arch="$1"
  local msi_arch="$2"

  cargo build --target "$rust_arch-pc-windows-msvc" --release

  powershell.exe -NoProfile -ExecutionPolicy Bypass -File extra/windows/msi/build-msi.ps1 \
    -Arch "$msi_arch" \
    -Version "$version" \
    -Exe "target/$rust_arch-pc-windows-msvc/release/browsers.exe" \
    -Out "$target_dir/Browsers_$msi_arch.msi"
}

mkdir -p "$target_dir"
rm -f "$target_dir/Browsers_x64.msi" "$target_dir/Browsers_arm64.msi"

package_arch x86_64 x64
package_arch aarch64 arm64
