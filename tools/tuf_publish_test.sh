#!/usr/bin/env bash
# Tests tools/tuf_publish.sh with throwaway keys and fake archives, nothing is published.
# Needs tuftool (cargo install tuftool --locked) and jq. Run it from anywhere:
#   tools/tuf_publish_test.sh
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/.." && pwd -P)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

failures=0

# where the archives are, which Actions sets
export GITHUB_REPOSITORY=Browsers-software/browsers

main() {
  create_repository "$work/repo" "$work/keys"
  create_repository "$work/other repo" "$work/other keys"
  site="$work/site"

  test_nothing_published
  test_first_publish
  test_archive_added_to_published_version
  test_renewal
  test_newer_version
  test_newer_version_with_same_minimum
  test_older_version
  test_pre_release
  test_archive_of_another_version
  test_wrong_key
  test_damaged_site
  test_platforms
  test_old_releases_format
  test_expired_site

  if [ "$failures" -ne 0 ]; then
    echo "$failures checks failed"
    exit 1
  fi
  echo "All checks passed"
}

# Makes a directory with its own root.json, like the repository has, signed by a new key in $2.
create_repository() {
  mkdir -p "$1/tools" "$1/resources/tuf"
  cp "$repo_root/tools/tuf_create_root.sh" "$1/tools/"
  "$1/tools/tuf_create_root.sh" "$2" > /dev/null
}

# Runs tuf_publish.sh in the fake repository, with the arguments after the key.
publish() {
  local key="$1"
  shift
  (cd "$work/repo" && "$repo_root/tools/tuf_publish.sh" "$site" "$key" "$@") > "$work/publish.log" 2>&1
}

publish_ok() {
  if ! publish "$work/keys/online.pem" "$@"; then
    cat "$work/publish.log"
    fail "publishing $* failed"
  fi
}

# Writes a fake archive of a platform (mac, windows or linux) with the release.json that the build
# scripts write, and a file besides it. $3 is the oldest system it runs on, or empty for no limit.
# It is in the resources of the bundle for macOS, and in the resources directory for the others.
make_platform_archive() {
  local platform="$1" version="$2" min_os="$3" file="$4"
  local dir="$work/archive-$platform-$version"
  local release_json="$dir/resources/release.json"
  if [ "$platform" = mac ]; then
    release_json="$dir/Browsers.app/Contents/Resources/release.json"
  fi
  mkdir -p "$(dirname "$release_json")"
  if [ -n "$min_os" ]; then
    printf '{"version":"%s","min_os":"%s"}\n' "$version" "$min_os" > "$release_json"
  else
    printf '{"version":"%s"}\n' "$version" > "$release_json"
  fi
  echo "$platform" > "$dir/app"
  mkdir -p "$(dirname "$file")"
  # ./ in front of the names, like the real archives have
  if [ "$platform" = mac ]; then
    tar -czf "$file" -C "$dir" ./Browsers.app
  else
    tar -czf "$file" -C "$dir" ./resources ./app
  fi
}

make_archive() {
  make_platform_archive mac "$1" "$2" "$3"
}

fail() {
  echo "FAIL: $1"
  failures=$((failures + 1))
}

expect() {
  local what="$1" expected="$2" actual="$3"
  if [ "$expected" = "$actual" ]; then
    echo "ok: $what"
  else
    fail "$what: expected '$expected', got '$actual'"
  fi
}

# The published target $1 downloaded from the site, which checks the signatures.
download_target() {
  rm -rf "$work/download"
  tuftool download --root "$work/keys/root.json" --allow-expired-repo --target-name "$1" \
    --metadata-url "file://$site/metadata" --targets-url "file://$site/targets" \
    "$work/download" > /dev/null 2>&1
  cat "$work/download/$1"
}

announced_version() {
  download_target latest-version.json | jq -r .version
}

# The versions in releases.json for a platform (macos if not given), in its order.
offered_versions() {
  download_target releases.json | jq -r --arg platform "${1:-macos}" '[.[$platform][]?.version] | join(",")'
}

# The names of the targets of the current targets.json, in a sorted list.
listed_targets() {
  jq -r '.signed.targets | keys | join(",")' "$(current_metadata targets)"
}

timestamp_version() {
  jq -r .signed.version "$site/metadata/timestamp.json"
}

# The path of the current snapshot.json or targets.json, found through timestamp.json.
current_metadata() {
  local snapshot
  snapshot="$(jq -r '.signed.meta["snapshot.json"].version' "$site/metadata/timestamp.json")"
  if [ "$1" = "snapshot" ]; then
    echo "$site/metadata/$snapshot.snapshot.json"
  else
    local targets
    targets="$(jq -r '.signed.meta["targets.json"].version' "$site/metadata/$snapshot.snapshot.json")"
    echo "$site/metadata/$targets.targets.json"
  fi
}

# The signatures are checked with the same root, so the old and the new timestamp can differ
# only by the time. A second between the runs makes sure they do.
wait_for_new_timestamp() {
  sleep 1
}

test_nothing_published() {
  publish_ok
  expect "nothing is published without a version" "no" "$([ -f "$site/metadata/timestamp.json" ] && echo yes || echo no)"
}

# Like the site was before the archives: a version, and nothing else.
test_first_publish() {
  publish_ok 1.0.9

  expect "first publish announces the version" "1.0.9" "$(announced_version)"
  expect "first publish has no releases yet" "latest-version.json" "$(listed_targets)"
}

test_archive_added_to_published_version() {
  make_archive 1.0.9 10.12.0 "$work/archives/1.0.9/browsers_mac.tar.gz"
  wait_for_new_timestamp
  publish_ok 1.0.9 "$work/archives/1.0.9/browsers_mac.tar.gz"

  expect "the version is still announced" "1.0.9" "$(announced_version)"
  expect "the archive is offered" "1.0.9" "$(offered_versions)"
  expect "the release says where its archive is" \
    "https://github.com/Browsers-software/browsers/releases/download/1.0.9/browsers_mac.tar.gz" \
    "$(download_target releases.json | jq -r '.macos[0].url')"
  expect "the archive is listed" \
    "browsers_mac_1.0.9.tar.gz,latest-version.json,releases.json" "$(listed_targets)"

  local listed actual
  listed="$(jq -r '.signed.targets["browsers_mac_1.0.9.tar.gz"].hashes.sha256' "$(current_metadata targets)")"
  actual="$(shasum --algorithm 256 "$work/archives/1.0.9/browsers_mac.tar.gz" | cut -d ' ' -f 1)"
  expect "the listed hash is the hash of the archive" "$actual" "$listed"

  expect "the archive is not on the site" "0" "$(find "$site/targets" -name '*.tar.gz' | wc -l | tr -d ' ')"
}

test_renewal() {
  local before
  before="$(timestamp_version)"
  wait_for_new_timestamp
  publish_ok

  expect "renewal makes new metadata" "yes" "$([ "$(timestamp_version)" -gt "$before" ] && echo yes || echo no)"
  expect "renewal keeps the version" "1.0.9" "$(announced_version)"
  expect "renewal keeps the releases" "1.0.9" "$(offered_versions)"
  expect "renewal keeps the archive entry" \
    "browsers_mac_1.0.9.tar.gz,latest-version.json,releases.json" "$(listed_targets)"
}

test_newer_version() {
  make_archive 1.0.10 11.0.0 "$work/archives/1.0.10/browsers_mac.tar.gz"
  wait_for_new_timestamp
  publish_ok 1.0.10 "$work/archives/1.0.10/browsers_mac.tar.gz"

  expect "a newer version is announced" "1.0.10" "$(announced_version)"
  expect "both minimum systems keep a release" "1.0.10,1.0.9" "$(offered_versions)"
}

test_newer_version_with_same_minimum() {
  make_archive 1.1.0 11.0.0 "$work/archives/1.1.0/browsers_mac.tar.gz"
  wait_for_new_timestamp
  publish_ok 1.1.0 "$work/archives/1.1.0/browsers_mac.tar.gz"

  expect "the newest version is announced" "1.1.0" "$(announced_version)"
  expect "a release replaces the older one for the same minimum" "1.1.0,1.0.9" "$(offered_versions)"
  expect "the metadata still lists the older archives" \
    "browsers_mac_1.0.10.tar.gz,browsers_mac_1.0.9.tar.gz,browsers_mac_1.1.0.tar.gz,latest-version.json,releases.json" \
    "$(listed_targets)"
}

test_older_version() {
  make_archive 1.0.5 10.12.0 "$work/archives/1.0.5/browsers_mac.tar.gz"
  wait_for_new_timestamp
  publish_ok 1.0.5 "$work/archives/1.0.5/browsers_mac.tar.gz"

  expect "an older version does not take back the announcement" "1.1.0" "$(announced_version)"
  expect "an older version does not change the releases" "1.1.0,1.0.9" "$(offered_versions)"
}

test_pre_release() {
  wait_for_new_timestamp
  publish_ok 1.2.0-beta

  expect "a pre-release is not announced" "1.1.0" "$(announced_version)"
}

test_archive_of_another_version() {
  # it says 1.1.0, but is attached to 1.1.1
  wait_for_new_timestamp
  if publish "$work/keys/online.pem" 1.1.1 "$work/archives/1.1.0/browsers_mac.tar.gz"; then
    fail "an archive of another version was accepted"
  else
    grep -q "is version 1.1.0, not 1.1.1" "$work/publish.log" || fail "the error does not name the versions"
    echo "ok: an archive of another version is refused"
  fi
  expect "the refused archive changes nothing" "1.1.0" "$(announced_version)"
}

test_wrong_key() {
  local before
  before="$(timestamp_version)"
  wait_for_new_timestamp
  if publish "$work/other keys/online.pem" 1.1.1 "$work/archives/1.1.0/browsers_mac.tar.gz"; then
    fail "a key that root.json does not trust was accepted"
  else
    echo "ok: a key that root.json does not trust is refused"
  fi
  expect "the wrong key changes nothing" "$before" "$(timestamp_version)"
}

test_damaged_site() {
  cp -R "$site" "$work/site.backup"
  # every publish leaves a releases.json behind, and the current one is named by its hash
  local hash
  hash="$(jq -r '.signed.targets["releases.json"].hashes.sha256' "$(current_metadata targets)")"
  echo '{"releases":[]}' > "$site/targets/$hash.releases.json"

  wait_for_new_timestamp
  if publish "$work/keys/online.pem" 1.1.1; then
    fail "a damaged site was accepted"
  else
    echo "ok: a damaged site is refused"
  fi

  rm -rf "$site"
  mv "$work/site.backup" "$site"
}

# Archives of every platform, and the order in which they are published.
test_platforms() {
  local previous_site="$site"
  site="$work/platform-site"
  local archives="$work/platform-archives"
  local notes="https://github.com/Browsers-software/browsers/releases/tag"

  make_platform_archive mac 2.0.0 11.0.0 "$archives/2.0.0/browsers_mac.tar.gz"
  make_platform_archive windows 2.0.0 "" "$archives/2.0.0/browsers_windows.tar.gz"
  make_platform_archive linux 2.0.0 "" "$archives/2.0.0/browsers_linux.tar.gz"
  publish_ok 2.0.0 "$archives/2.0.0/browsers_mac.tar.gz" "$archives/2.0.0/browsers_windows.tar.gz" \
    "$archives/2.0.0/browsers_linux.tar.gz"
  expect "every platform is offered" "2.0.0;2.0.0;2.0.0" \
    "$(offered_versions macos);$(offered_versions windows);$(offered_versions linux)"
  expect "every archive is listed" \
    "browsers_linux_2.0.0.tar.gz,browsers_mac_2.0.0.tar.gz,browsers_windows_2.0.0.tar.gz,latest-version.json,releases.json" \
    "$(listed_targets)"
  expect "a release has its release notes" "$notes/2.0.0" \
    "$(download_target releases.json | jq -r '.windows[0].release_notes')"
  expect "a release says its minimum system" "11.0.0" "$(download_target releases.json | jq -r '.macos[0].min_os')"
  expect "a release without a limit has no minimum" "null" \
    "$(download_target releases.json | jq -r '.windows[0].min_os')"
  expect "no archive is on the site" "0" "$(find "$site/targets" -name '*.tar.gz' | wc -l | tr -d ' ')"

  # only macOS has an archive of the new version
  make_platform_archive mac 2.1.0 11.0.0 "$archives/2.1.0/browsers_mac.tar.gz"
  wait_for_new_timestamp
  publish_ok 2.1.0 "$archives/2.1.0/browsers_mac.tar.gz"
  expect "the platforms without an archive keep their release" "2.1.0;2.0.0;2.0.0" \
    "$(offered_versions macos);$(offered_versions windows);$(offered_versions linux)"

  # Windows is added to the version later, which does not take away what is there
  make_platform_archive windows 2.1.0 "" "$archives/2.1.0/browsers_windows.tar.gz"
  wait_for_new_timestamp
  publish_ok 2.1.0 "$archives/2.1.0/browsers_windows.tar.gz"
  expect "a platform added to a version keeps the others" "2.1.0;2.1.0;2.0.0" \
    "$(offered_versions macos);$(offered_versions windows);$(offered_versions linux)"
  expect "the version is still announced" "2.1.0" "$(announced_version)"

  # a release that needs a newer macOS is added next to the one that does not
  make_platform_archive mac 2.2.0 12.0.0 "$archives/2.2.0/browsers_mac.tar.gz"
  wait_for_new_timestamp
  publish_ok 2.2.0 "$archives/2.2.0/browsers_mac.tar.gz"
  expect "each minimum system keeps a release, per platform" "2.2.0,2.1.0;2.1.0" \
    "$(offered_versions macos);$(offered_versions windows)"

  # the archives that are refused
  make_platform_archive windows 2.1.0 "" "$archives/wrong/browsers_windows.tar.gz"
  wait_for_new_timestamp
  if publish "$work/keys/online.pem" 2.3.0 "$archives/wrong/browsers_windows.tar.gz"; then
    fail "a Windows archive of another version was accepted"
  else
    grep -q "is version 2.1.0, not 2.3.0" "$work/publish.log" || fail "the error does not name the versions"
    echo "ok: a Windows archive of another version is refused"
  fi

  make_platform_archive linux 2.3.0 "eleven" "$archives/bad/browsers_linux.tar.gz"
  if publish "$work/keys/online.pem" 2.3.0 "$archives/bad/browsers_linux.tar.gz"; then
    fail "an archive with a minimum system that is not a version was accepted"
  else
    grep -q "which is not like" "$work/publish.log" || fail "the error does not name the minimum"
    echo "ok: an archive with a minimum system that is not a version is refused"
  fi

  mkdir -p "$archives/other"
  cp "$archives/2.0.0/browsers_linux.tar.gz" "$archives/other/browsers.tar.gz"
  wait_for_new_timestamp
  if publish "$work/keys/online.pem" 2.2.0 "$archives/other/browsers.tar.gz"; then
    fail "an archive that is not of a platform was accepted"
  else
    grep -q "is not the archive of a platform" "$work/publish.log" || fail "the error does not say what is wrong"
    echo "ok: an archive that is not of a platform is refused"
  fi
  expect "the refused archives change nothing" "2.2.0,2.1.0;2.1.0;2.0.0" \
    "$(offered_versions macos);$(offered_versions windows);$(offered_versions linux)"

  site="$previous_site"
}

# The first releases.json had one list, with the platform inside each release.
test_old_releases_format() {
  local previous_site="$site"
  site="$work/old-format-site"
  mkdir -p "$work/old-format-input"
  echo '{"version":"1.0.9"}' > "$work/old-format-input/latest-version.json"
  echo '{"releases":[{"version":"1.0.9","macos":{"archive":"browsers_mac_1.0.9.tar.gz","min_os":"10.12.0","url":"https://github.com/Browsers-software/browsers/releases/download/1.0.9/browsers_mac.tar.gz"}}]}' \
    > "$work/old-format-input/releases.json"
  tuftool create --root "$work/repo/resources/tuf/root.json" --key "$work/keys/online.pem" \
    --add-targets "$work/old-format-input" --outdir "$work/old-format-signed" \
    --targets-version 1 --targets-expires 'in 30 days' \
    --snapshot-version 1 --snapshot-expires 'in 30 days' \
    --timestamp-version 1 --timestamp-expires 'in 30 days' > /dev/null 2>&1
  cp -R -L "$work/old-format-signed" "$site"

  make_archive 1.0.10 11.0.0 "$work/archives/old-format/browsers_mac.tar.gz"
  publish_ok 1.0.10 "$work/archives/old-format/browsers_mac.tar.gz"
  expect "a release in the old format is kept" "1.0.10,1.0.9" "$(offered_versions)"
  expect "and keeps its address and minimum system" \
    "10.12.0 https://github.com/Browsers-software/browsers/releases/download/1.0.9/browsers_mac.tar.gz" \
    "$(download_target releases.json | jq -r '.macos[1] | "\(.min_os) \(.url)"')"

  site="$previous_site"
}

# A renewal is what fixes metadata that has expired, say after the weekly run was off for a while.
test_expired_site() {
  site="$work/expired-site"
  mkdir -p "$work/expired-input"
  echo '{"version":"1.0.9"}' > "$work/expired-input/latest-version.json"
  tuftool create --root "$work/repo/resources/tuf/root.json" --key "$work/keys/online.pem" \
    --add-targets "$work/expired-input" --outdir "$work/expired-signed" \
    --targets-version 1 --targets-expires 2020-01-01T00:00:00Z \
    --snapshot-version 1 --snapshot-expires 2020-01-01T00:00:00Z \
    --timestamp-version 1 --timestamp-expires 2020-01-01T00:00:00Z > /dev/null 2>&1
  cp -R -L "$work/expired-signed" "$site"

  publish_ok
  expect "an expired site is renewed" "1.0.9" "$(announced_version)"
  local expires
  expires="$(jq -r .signed.expires "$site/metadata/timestamp.json")"
  expect "the renewed metadata has not expired" "yes" "$([[ "$expires" > "$(date -u +%Y-%m-%dT%H:%M:%SZ)" ]] && echo yes || echo no)"
}

main "$@"
