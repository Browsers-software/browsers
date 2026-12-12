#!/usr/bin/env bash

# Makes an ad-hoc signed copy of Browsers.app with the App Sandbox enabled,
# to see which features keep working in a sandboxed (e.g Mac App Store) build.
# Not for distribution: a Mac App Store build also needs a provisioning profile.
#
# Usage: extra/macos/sandbox-test.sh target/universal-apple-darwin/release/Browsers.app

# exit when any command fails
set -e

source_app="${1:?usage: $0 <path to Browsers.app>}"
target_app='target/sandbox-test/Browsers.app'

rm -rf "${target_app:?}"
mkdir -p "$(dirname "$target_app")"
cp -R "$source_app" "$target_app"

entitlements=$(mktemp)
trap 'rm -f "$entitlements"' EXIT
extra/macos/make-entitlements.sh "$entitlements"

codesign --force --sign - --options runtime --entitlements "$entitlements" "$target_app"

echo "Signed $target_app, check its entitlements with:"
echo "  codesign -d --entitlements - --xml $target_app"
