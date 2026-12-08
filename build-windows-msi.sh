#!/usr/bin/env bash

# Builds target/msi/Browsers_x64.msi and target/msi/Browsers_arm64.msi, unsigned.
# Run on Windows in Git Bash, packaging only uses what comes with Windows.

# exit when any command fails
set -e

target_dir='target/msi'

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

rm -rf "${target_dir:?}"

package_arch x86_64 x64
package_arch aarch64 arm64
