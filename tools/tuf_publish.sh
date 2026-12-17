#!/usr/bin/env bash
# Signs the metadata of the update check, see src/update_check.rs.
# The site directory is published as is, so it must hold what was published before.
#
# Run from the repository root:
#   tools/tuf_publish.sh <site directory> <online key> [version [archive]]
#
# The archive is the browsers_mac.tar.gz of that version. The metadata gets its hash and length,
# and the address of the file on the GitHub release (of $GITHUB_REPOSITORY, which Actions sets),
# so that the app can download it and check it. The archive itself is not published.
# Without a version, the published one is signed again, which renews the expiry dates.
# Needs tuftool (cargo install tuftool --locked) and jq.
set -euo pipefail

main() {
  if [ "$#" -lt 2 ]; then
    echo "Usage: $0 <site directory> <online key> [version [archive]]"
    exit 1
  fi
  if [ -n "${4:-}" ] && [ -z "${GITHUB_REPOSITORY:-}" ]; then
    echo "GITHUB_REPOSITORY is needed to say where the archive is, like Browsers-software/browsers"
    exit 1
  fi

  local site_dir="$1"
  local online_key="$2"
  local requested_version="${3:-}" # empty if not given
  local requested_archive="${4:-}" # empty if not given

  prepare_paths "$site_dir"

  local version
  version="$(choose_version "$requested_version")"
  if [ -z "$version" ]; then
    echo "Nothing has been published yet"
    return
  fi

  prepare_input "$version" "$requested_version" "$requested_archive"
  sign_repository "$online_key" "$temp_dir/repository"
  verify_repository "$temp_dir/repository"
  add_to_site "$temp_dir/repository"

  echo "Signed version $version"
}

# Sets the paths which the other functions use.
prepare_paths() {
  mkdir -p "$1"

  # tuftool reads file:// addresses, which need full paths
  root_json="$(realpath resources/tuf/root.json)"
  site="$(realpath "$1")"

  # clients reject metadata with a lower number than they have seen, the time only grows
  number="$(date +%s)"

  # scratch space, deleted when the script ends
  temp_dir="$(mktemp -d)"
  trap 'rm -rf "$temp_dir"' EXIT
}

# Prints the version to announce, or nothing if there is none.
choose_version() {
  local requested="$1"

  if [ -n "$requested" ] && ! is_release "$requested"; then
    # to stderr, as stdout is the result of this function
    echo "Not announcing $requested" >&2
    requested=""
  fi

  if [ ! -f "$site/metadata/timestamp.json" ]; then
    echo "$requested"
    return
  fi

  # Bash does not stop on errors inside $(...), hence the "|| return 1" here and below.
  local published
  published="$(announced_version "$site")" || return 1
  # a damaged file must not be signed over, which would make it look like it was meant
  published_releases > /dev/null || return 1
  if [ -z "$requested" ]; then
    echo "$published"
  else
    # a fix released for an older version must not take the announcement back
    newest_version "$published" "$requested"
  fi
}

# True for versions like 1.2.3, false for pre-releases like 1.2.3-beta.
is_release() {
  echo "$1" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'
}

newest_version() {
  # --version-sort puts 1.0.10 after 1.0.9
  printf '%s\n' "$@" | sort --version-sort | tail -n 1
}

# Checks the signatures of the repository in directory $1 and prints the version it announces.
announced_version() {
  download_targets "$1" "$temp_dir/download" latest-version.json || return 1
  version_in "$temp_dir/download/latest-version.json"
}

# Prints the 1.2.3 of a file with {"version":"1.2.3"}, and fails if there is none.
version_in() {
  grep -Eo '[0-9]+\.[0-9]+\.[0-9]+' "$1"
}

# Checks the signatures of the repository in directory $1, and downloads the targets
# named by the arguments after $2 into directory $2.
download_targets() {
  local repository="$1"
  local download_dir="$2"
  shift 2

  local names=()
  local name
  for name in "$@"; do
    names+=(--target-name "$name")
  done

  rm -rf "$download_dir"
  # tuftool's messages go to stderr, so that stdout stays free for results
  tuftool download --root "$root_json" --allow-expired-repo "${names[@]}" \
    --metadata-url "file://$repository/metadata" --targets-url "file://$repository/targets" \
    "$download_dir" >&2
}

# Fills $temp_dir/input with the files to sign for version $1.
# An archive belongs to the version it was built for, so the archive $3 only counts
# when the version to announce is the requested version $2.
prepare_input() {
  local version="$1"
  local requested_version="$2"
  local archive="$3"

  mkdir "$temp_dir/input"
  echo "{\"version\":\"$version\"}" > "$temp_dir/input/latest-version.json"

  if [ -n "$archive" ] && [ "$version" = "$requested_version" ]; then
    add_release "$version" "$archive"
  fi
}

# Adds the archive of version $1 to the input, and the release to the list of releases.
add_release() {
  local version="$1"
  local archive="$2"
  local name="browsers_mac_$version.tar.gz"

  local extracted="$temp_dir/extracted"
  mkdir "$extracted"
  tar -xzf "$archive" -C "$extracted"
  local plist="$extracted/Browsers.app/Contents/Info.plist"

  # a wrong file attached to a release must not become an update
  local bundle_version
  bundle_version="$(plist_value "$plist" CFBundleShortVersionString)" || return 1
  if [ "$bundle_version" != "$version" ]; then
    echo "$archive is version $bundle_version, not $version" >&2
    return 1
  fi
  local min_os
  min_os="$(plist_value "$plist" LSMinimumSystemVersion)" || return 1

  # the file on the release has the name which the archive has here
  local url="https://github.com/$GITHUB_REPOSITORY/releases/download/$version/$(basename "$archive")"

  cp "$archive" "$temp_dir/input/$name"
  published_releases | merge_releases "$version" "$name" "$min_os" "$url" > "$temp_dir/input/releases.json"
}

# Prints the 1.2.3 which follows the key $2 in the XML property list $1, and fails if there is none.
plist_value() {
  grep -A1 "<key>$2</key>" "$1" | grep -Eo '[0-9]+(\.[0-9]+)*'
}

# Prints the releases that are published, as JSON.
published_releases() {
  if [ -f "$site/metadata/timestamp.json" ] && lists_releases "$site"; then
    download_targets "$site" "$temp_dir/releases" releases.json
    cat "$temp_dir/releases/releases.json"
  else
    echo '{"releases":[]}'
  fi
}

# True if the repository in directory $1 has releases.json, which the first releases did not have.
# The signatures are checked when it is downloaded, so this only reads the newest targets.json.
lists_releases() {
  local newest
  newest="$(ls "$1/metadata/"*.targets.json | sort --version-sort | tail -n 1)"
  jq -e '.signed.targets["releases.json"]' "$newest" > /dev/null
}

# Reads releases.json, and prints it with the release of version $1, archive $2, minimum
# macOS $3 and download address $4 in it. Only the newest release of each minimum macOS is kept, and the newest is first.
# That way those who are on an old macOS can still be offered the last version for it.
merge_releases() {
  jq --arg version "$1" --arg archive "$2" --arg min_os "$3" --arg url "$4" '
    def numbers: split(".") | map(tonumber);
    [ .releases[] | select(.version != $version) ]
      + [ {version: $version, macos: {archive: $archive, min_os: $min_os, url: $url}} ]
    | group_by(.macos.min_os)
    | map(max_by(.version | numbers))
    | sort_by(.version | numbers) | reverse
    | {releases: .}'
}

# Writes a repository signed with key $1 into directory $2, from the files in $temp_dir/input.
# Once there is one, its metadata and the targets that are not in the input are kept.
sign_repository() {
  local key="$1"
  local output_dir="$2"
  local expires='in 30 days'

  local options=(
    --root "$root_json" --key "$key" --add-targets "$temp_dir/input" --outdir "$temp_dir/signed"
    --targets-version "$number" --targets-expires "$expires"
    --snapshot-version "$number" --snapshot-expires "$expires"
    --timestamp-version "$number" --timestamp-expires "$expires"
  )
  if [ -f "$site/metadata/timestamp.json" ]; then
    tuftool update "${options[@]}" --allow-expired-repo --metadata-url "file://$site/metadata"
  else
    tuftool create "${options[@]}"
  fi

  # tuftool makes shortcuts to the input files, -L copies the files themselves
  cp -R -L "$temp_dir/signed" "$output_dir"
}

# Fails if root.json does not trust the key which signed the repository in directory $1,
# or if a file that was signed is not what the metadata says. tuftool checks the hashes.
verify_repository() {
  # the names have no spaces
  download_targets "$1" "$temp_dir/verified" $(ls "$temp_dir/input")
}

# Keeps the older files, as clients need every N.root.json to follow key changes.
add_to_site() {
  mkdir -p "$site/metadata" "$site/targets"
  cp "$1/metadata/"* "$site/metadata/"
  cp "$1/targets/"* "$site/targets/"
  # the archives are on the GitHub release, only their hashes are published
  rm -f "$site/targets/"*.browsers_mac_*.tar.gz
}

main "$@"
