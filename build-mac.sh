#!/usr/bin/env bash

# exit when any command fails
set -e

# Load in some secrets
if test -f .env; then
  source .env
fi

target_dir='target/universal-apple-darwin/release'

build_binary() {
  # Set minimum macOS version to support older OS versions
  export MACOSX_DEPLOYMENT_TARGET=10.12

  # Build x86_64 binary (also re-creates target/universal-apple-darwin/meta/Info.plist)
  cargo build --target x86_64-apple-darwin --release

  # Build ARM64 binary (also re-creates target/universal-apple-darwin/meta/Info.plist)
  cargo build --target aarch64-apple-darwin --release

  # Clean universal binary and app bundle
  rm -rf "${target_dir:?}/"

  # Build universal binary
  mkdir -p "$target_dir/"
  lipo -create -output "$target_dir/Browsers" target/x86_64-apple-darwin/release/browsers target/aarch64-apple-darwin/release/browsers
}

build_app_bundle() {
  # Build .app bundle
  mkdir -p "$target_dir/Browsers.app/Contents"
  mkdir -p "$target_dir/Browsers.app/Contents/MacOS"
  mkdir -p "$target_dir/Browsers.app/Contents/Resources"
  mkdir -p "$target_dir/Browsers.app/Contents/Resources/i18n/en-US"
  mkdir -p "$target_dir/Browsers.app/Contents/Resources/icons"
  mkdir -p "$target_dir/Browsers.app/Contents/Resources/icons/512x512"
  mkdir -p "$target_dir/Browsers.app/Contents/Resources/repository"
  mkdir -p "$target_dir/Browsers.app/Contents/Resources/shortcuts"
  # FYI: extra/macos/Info.plist is copied
  #      to target/universal-apple-darwin/meta/Info.plist
  #      by build.rs (because it also sets version from Cargo.toml)
  cp target/universal-apple-darwin/meta/Info.plist target/universal-apple-darwin/release/Browsers.app/Contents/Info.plist
  cp extra/macos/icons/Browsers.icns "$target_dir/Browsers.app/Contents/Resources/Browsers.icns"
  # Used, when this app is sandboxed, to route launching another app with arguments through a
  # Shortcuts automation instead of a direct `open --args` call, which loses the arguments under
  # the sandbox - see src/macos/shortcuts_launcher.rs.
  cp resources/shortcuts/BrowsersLauncher.shortcut "$target_dir/Browsers.app/Contents/Resources/shortcuts/BrowsersLauncher.shortcut"
  cp resources/icons/512x512/software.Browsers.png "$target_dir/Browsers.app/Contents/Resources/icons/512x512/software.Browsers.png"
  cp resources/i18n/en-US/builtin.ftl "$target_dir/Browsers.app/Contents/Resources/i18n/en-US/builtin.ftl"
  cp resources/repository/application-repository.toml "$target_dir/Browsers.app/Contents/Resources/repository/application-repository.toml"
  cp target/universal-apple-darwin/release/Browsers "$target_dir/Browsers.app/Contents/MacOS/Browsers"
}

sign_app_bundle() {
  # App Sandbox entitlements
  local entitlements_file='target/universal-apple-darwin/meta/Entitlements.plist'
  extra/macos/make-entitlements.sh "$entitlements_file"

  # Sign with hardened runtime (hardened runtime is required for notarization)
  rcodesign sign \
    --p12-file "$P12_FILE" \
    --p12-password "$P12_PASSWORD" \
    --code-signature-flags runtime \
    --entitlements-xml-file "$entitlements_file" \
    "./$target_dir/Browsers.app"
}

# Mac App Store build: a copy of the unsigned app bundle, signed with the App Store certificates
# and provisioning profile, and packaged as a .pkg to upload to App Store Connect.
# Needs MAC_APP_STORE_PROVISIONING_PROFILE_FILE, MAC_APP_STORE_APPLICATION_P12_FILE and
# MAC_APP_STORE_INSTALLER_P12_FILE, with MAC_APP_STORE_*_P12_PASSWORD for the .p12 files.
# MAC_APP_STORE_BUILD_NUMBER is the CFBundleVersion, which has to increase for each upload
# (it is the version of the app otherwise).
package_app_store() {
  local app_store_dir="./$target_dir/app-store"
  local app_dir="$app_store_dir/Browsers.app"
  local unsigned_pkg="$app_store_dir/Browsers_unsigned.pkg"

  rm -rf "${app_store_dir:?}"
  mkdir -p "$app_store_dir"
  cp -R "./$target_dir/Browsers.app" "$app_dir"
  cp "$MAC_APP_STORE_PROVISIONING_PROFILE_FILE" "$app_dir/Contents/embedded.provisionprofile"
  if [ -n "$MAC_APP_STORE_BUILD_NUMBER" ]; then
    /usr/libexec/PlistBuddy -c "Set :CFBundleVersion $MAC_APP_STORE_BUILD_NUMBER" "$app_dir/Contents/Info.plist"
  fi

  # Unlike Developer ID, no hardened runtime or notarization is needed,
  # and the entitlements keep the application and team identifiers that the profile allows
  rcodesign sign \
    --p12-file "$MAC_APP_STORE_APPLICATION_P12_FILE" \
    --p12-password "$MAC_APP_STORE_APPLICATION_P12_PASSWORD" \
    --entitlements-xml-file extra/macos/Entitlements.plist \
    "$app_dir"

  productbuild --component "$app_dir" /Applications "$unsigned_pkg"
  rcodesign sign \
    --p12-file "$MAC_APP_STORE_INSTALLER_P12_FILE" \
    --p12-password "$MAC_APP_STORE_INSTALLER_P12_PASSWORD" \
    "$unsigned_pkg" "$app_store_dir/Browsers.pkg"
}

notarize_app_bundle() {
  rcodesign notary-submit \
    --api-key-path "$NOTARY_API_KEY_JSON_FILE" \
    --staple \
    "./$target_dir/Browsers.app"
}

build_dmg() {
  # Build .dmg disk image installer
  cd extra/macos/dmg || exit
  ./mac-dmg-build.sh
  cd ../../../
}

# This is a good format for auto-updating
make_archives() {
  rm -f "./${target_dir:?}/browsers_mac.tar.gz"
  rm -f "./${target_dir:?}/browsers_mac.tar.gz.sha256"
  rm -f "./${target_dir:?}/browsers_mac.tar.gz.sig"

  rm -f "./${target_dir:?}/browsers_mac.tar.xz"
  rm -f "./${target_dir:?}/browsers_mac.tar.xz.sha256"
  rm -f "./${target_dir:?}/browsers_mac.tar.xz.sig"

  # .tar.gz
  tar -zcf "./$target_dir/browsers_mac.tar.gz" \
    -C "./$target_dir" \
    ./Browsers.app

  create_signatures "$target_dir" "browsers_mac.tar.gz"

  # .tar.xz
  tar -Jcf "./$target_dir/browsers_mac.tar.xz" \
    -C "./$target_dir" \
    ./Browsers.app

  create_signatures "$target_dir" "browsers_mac.tar.xz"
}

create_signatures() {
  local target_dir="$1"
  local file_name="$2"

  # creates $filename.sha256
  shasum --algorithm 256 "./$target_dir/$file_name" | cut -f1 -d' ' > "./$target_dir/$file_name.sha256"

  # creates $filename.sig
  signify -S -s "$APPCAST_SECRET_KEY_FILE" -m "./$target_dir/$file_name"
}

build_binary
build_app_bundle
# only when the App Store secrets are given, so a local build doesn't need them
if [ -n "$MAC_APP_STORE_PROVISIONING_PROFILE_FILE" ]; then
  package_app_store
fi
sign_app_bundle
notarize_app_bundle
build_dmg
make_archives