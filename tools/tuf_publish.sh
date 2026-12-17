#!/usr/bin/env bash
# Signs the metadata of the update check, see src/update_check.rs.
# The site directory is published as is, so it must hold what was published before.
#
# Run from the repository root:
#   tools/tuf_publish.sh <site directory> <online key> [version [archive...]]
#
# The archives are the browsers_mac.tar.gz, browsers_windows.tar.gz and browsers_linux.tar.gz of that
# version, as many as there are. Each has a release.json with its version, which must be that version,
# and the oldest system it runs on, if there is a limit.
# It is in the resources directory of the archive, which is Browsers.app/Contents/Resources for macOS.
# The metadata gets the hash and length of each, and the address of the file on the GitHub release
# (of $GITHUB_REPOSITORY, which Actions sets), so that the app can download it and check it.
# The archives themselves are not published.
# Without a version, the published one is signed again, which renews the expiry dates.
# Needs tuftool (cargo install tuftool --locked) and jq.
set -euo pipefail

main() {
  if [ "$#" -lt 2 ]; then
    echo "Usage: $0 <site directory> <online key> [version [archive...]]"
    exit 1
  fi
  if [ "$#" -ge 4 ] && [ -z "${GITHUB_REPOSITORY:-}" ]; then
    echo "GITHUB_REPOSITORY is needed to say where the archive is, like Browsers-software/browsers"
    exit 1
  fi

  local site_dir="$1"
  local online_key="$2"
  local requested_version="${3:-}" # empty if not given
  # the archives are all that follow, which may be none
  shift $(($# < 3 ? $# : 3))

  prepare_paths "$site_dir"

  local version
  version="$(choose_version "$requested_version")"
  if [ -z "$version" ]; then
    echo "Nothing has been published yet"
    return
  fi

  prepare_input "$version" "$requested_version" "$@"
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
# An archive belongs to the version it was built for, so the archives after $2 only count
# when the version to announce is the requested version $2.
prepare_input() {
  local version="$1"
  local requested_version="$2"
  shift 2

  mkdir "$temp_dir/input"
  echo "{\"version\":\"$version\"}" > "$temp_dir/input/latest-version.json"

  if [ "$#" -gt 0 ] && [ "$version" = "$requested_version" ]; then
    published_releases > "$temp_dir/releases.json" || return 1
    local archive
    for archive in "$@"; do
      add_release "$version" "$archive" || return 1
    done
    cp "$temp_dir/releases.json" "$temp_dir/input/releases.json"
  fi
}

# Adds the archive $2 of version $1 to the input, and the release to the list of releases.
add_release() {
  local version="$1"
  local archive="$2"

  # the platform is told by the name that the file has on the release
  local platform short release_json
  case "$(basename "$archive")" in
    browsers_mac.tar.gz) platform=macos short=mac release_json=Browsers.app/Contents/Resources/release.json ;;
    browsers_windows.tar.gz) platform=windows short=windows release_json=resources/release.json ;;
    browsers_linux.tar.gz) platform=linux short=linux release_json=resources/release.json ;;
    *)
      echo "$archive is not the archive of a platform" >&2
      return 1
      ;;
  esac
  local name="browsers_${short}_$version.tar.gz"

  local extracted="$temp_dir/extracted-$short"
  mkdir "$extracted"
  tar -xzf "$archive" -C "$extracted"

  # a wrong file attached to a release must not become an update
  local found_version min_os
  found_version="$(jq -er .version "$extracted/$release_json")" || {
    echo "$archive has no version in its $release_json" >&2
    return 1
  }
  if [ "$found_version" != "$version" ]; then
    echo "$archive is version $found_version, not $version" >&2
    return 1
  fi
  min_os="$(jq -r '.min_os // ""' "$extracted/$release_json")"
  # the app skips a release whose minimum it can not read
  if [ -n "$min_os" ] && ! echo "$min_os" | grep -Eq '^[0-9]+(\.[0-9]+){0,2}$'; then
    echo "$archive has minimum system $min_os, which is not like 11.0 or 10.0.19041" >&2
    return 1
  fi

  # the file on the release has the name which the archive has here
  local url="https://github.com/$GITHUB_REPOSITORY/releases/download/$version/$(basename "$archive")"
  local release_notes="https://github.com/$GITHUB_REPOSITORY/releases/tag/$version"

  cp "$archive" "$temp_dir/input/$name"
  merge_releases "$platform" "$version" "$name" "$min_os" "$url" "$release_notes" \
    < "$temp_dir/releases.json" > "$temp_dir/releases.next"
  mv "$temp_dir/releases.next" "$temp_dir/releases.json"
}

# Prints the releases that are published, as JSON.
published_releases() {
  if [ -f "$site/metadata/timestamp.json" ] && lists_releases "$site"; then
    download_targets "$site" "$temp_dir/releases" releases.json
    # the first releases.json had one list, with the platform inside each release
    jq 'if has("releases") then {macos: [.releases[] | select(.macos) | {version} + .macos]} else . end' \
      "$temp_dir/releases/releases.json"
  else
    echo '{}'
  fi
}

# True if the repository in directory $1 has releases.json, which the first releases did not have.
# The signatures are checked when it is downloaded, so this only reads the newest targets.json.
lists_releases() {
  local newest
  newest="$(ls "$1/metadata/"*.targets.json | sort --version-sort | tail -n 1)"
  jq -e '.signed.targets["releases.json"]' "$newest" > /dev/null
}

# Reads releases.json, and prints it with a release in the list of platform $1.
# The release is version $2, archive $3, minimum system $4 (which may be empty), download address $5
# and release notes address $6.
# Only the newest release of each minimum system is kept in the list, and the newest is first.
# That way those who are on an old system can still be offered the last version for it.
merge_releases() {
  jq --arg platform "$1" --arg version "$2" --arg archive "$3" --arg min_os "$4" --arg url "$5" \
    --arg release_notes "$6" '
    def numbers: split(".") | map(tonumber);
    ({version: $version, archive: $archive}
      + (if $min_os == "" then {} else {min_os: $min_os} end)
      + {url: $url, release_notes: $release_notes}) as $release
    | .[$platform] = (
      [ (.[$platform] // [])[] | select(.version != $version) ] + [ $release ]
      | group_by(.min_os)
      | map(max_by(.version | numbers))
      | sort_by(.version | numbers) | reverse)'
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
  rm -f "$site/targets/"*.browsers_{mac,windows,linux}_*.tar.gz
}

main "$@"
