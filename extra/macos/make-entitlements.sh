#!/usr/bin/env bash

# Writes extra/macos/Entitlements.plist to the given file, without the application and team
# identifiers. Those need a provisioning profile, which Developer ID and ad-hoc signatures don't have.
#
# Usage: extra/macos/make-entitlements.sh <output file>

# exit when any command fails
set -e

output_file="${1:?usage: $0 <output file>}"

cp "$(dirname "$0")/Entitlements.plist" "$output_file"
/usr/libexec/PlistBuddy -c 'Delete :com.apple.application-identifier' "$output_file"
/usr/libexec/PlistBuddy -c 'Delete :com.apple.developer.team-identifier' "$output_file"
