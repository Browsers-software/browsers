#!/usr/bin/env bash

# Builds target/msix/Browsers.msixbundle (x64 + ARM64), unsigned.
# Run on Windows in Git Bash, needs makeappx.exe and makepri.exe from the Windows SDK.

# exit when any command fails
set -e

# The defaults are for local testing.
# For the Store, set these to the values from Partner Center -> Product identity.
identity_name="${MSIX_IDENTITY_NAME:-BrowsersDev}"
publisher="${MSIX_PUBLISHER:-CN=BrowsersDev}"
publisher_display_name="${MSIX_PUBLISHER_DISPLAY_NAME:-Browsers.software}"

target_dir='target/msix'

# The Store reserves the fourth part, so it must be 0
cargo_version=$(sed -n 's/^version = "\([0-9]*\.[0-9]*\.[0-9]*\).*"/\1/p' Cargo.toml | head -n 1)
version="$cargo_version.0"

find_sdk_tool() {
  ls '/c/Program Files (x86)/Windows Kits/10/bin/'*/x64/"$1" | sort -V | tail -n 1
}
makeappx="${MAKEAPPX:-$(find_sdk_tool makeappx.exe)}"
makepri="${MAKEPRI:-$(find_sdk_tool makepri.exe)}"

package_arch() {
  local rust_arch="$1"
  local msix_arch="$2"
  local layout_dir="$target_dir/$msix_arch"

  cargo build --target "$rust_arch-pc-windows-msvc" --release

  mkdir -p "$layout_dir/resources/icons/512x512" "$layout_dir/resources/repository"
  cp "target/$rust_arch-pc-windows-msvc/release/browsers.exe" "$layout_dir/"
  cp resources/icons/512x512/software.Browsers.png "$layout_dir/resources/icons/512x512/"
  cp resources/repository/application-repository.toml "$layout_dir/resources/repository/"
  # says which version this is, like the release.json of the archives
  printf '{"version":"%s"}\n' "$cargo_version" > "$layout_dir/resources/release.json"
  cp -r extra/windows/msix/Assets "$layout_dir/"

  sed -e "s|@IDENTITY_NAME@|$identity_name|" \
    -e "s|@PUBLISHER@|$publisher|" \
    -e "s|@PUBLISHER_DISPLAY_NAME@|$publisher_display_name|" \
    -e "s|@VERSION@|$version|" \
    -e "s|@ARCH@|$msix_arch|" \
    extra/windows/msix/AppxManifest.xml > "$layout_dir/AppxManifest.xml"

  # resources.pri indexes the icon variants (scale-*, targetsize-*), Windows ignores them without it.
  # MSYS_NO_PATHCONV stops Git Bash from rewriting /d, /p etc into file paths
  MSYS_NO_PATHCONV=1 "$makepri" new /o /pr "$layout_dir" /cf "$target_dir/priconfig.xml" \
    /mn "$layout_dir/AppxManifest.xml" /of "$layout_dir/resources.pri"

  MSYS_NO_PATHCONV=1 "$makeappx" pack /o /d "$layout_dir" /p "$target_dir/packages/Browsers_$msix_arch.msix"
}

rm -rf "${target_dir:?}"
mkdir -p "$target_dir/packages"

MSYS_NO_PATHCONV=1 "$makepri" createconfig /o /cf "$target_dir/priconfig.xml" /dq en-US
# by default scales are split into separate .pri files, which a single package never loads
sed -i.bak '/<packaging>/,/<\/packaging>/d' "$target_dir/priconfig.xml"

package_arch x86_64 x64
package_arch aarch64 arm64

MSYS_NO_PATHCONV=1 "$makeappx" bundle /o /bv "$version" /d "$target_dir/packages" /p "$target_dir/Browsers.msixbundle"
