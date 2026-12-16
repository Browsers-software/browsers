#!/usr/bin/env bash
# Signs the metadata of the update check, see src/update_check.rs.
# The site directory is published as is, so it must hold what was published before.
#
# Run from the repository root:
#   tools/tuf_publish.sh <site directory> <online key> [version]
#
# Without a version, the published one is signed again, which renews the expiry dates.
# Needs tuftool: cargo install tuftool --locked
set -euo pipefail

main() {
  if [ "$#" -lt 2 ]; then
    echo "Usage: $0 <site directory> <online key> [version]"
    exit 1
  fi

  local site_dir="$1"
  local online_key="$2"
  local requested_version="${3:-}" # empty if not given

  prepare_paths "$site_dir"

  local version
  version="$(choose_version "$requested_version")"
  if [ -z "$version" ]; then
    echo "Nothing has been published yet"
    return
  fi

  sign_repository "$version" "$online_key" "$temp_dir/repository"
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
  local download_dir="$temp_dir/download"
  rm -rf "$download_dir"

  # tuftool's messages go to stderr, so that only the version is printed
  tuftool download --root "$root_json" --allow-expired-repo \
    --metadata-url "file://$1/metadata" --targets-url "file://$1/targets" "$download_dir" >&2 || return 1

  # prints the 1.2.3 of {"version":"1.2.3"}, and fails if there is none
  grep -Eo '[0-9]+\.[0-9]+\.[0-9]+' "$download_dir/latest-version.json"
}

# Writes a repository announcing version $1, signed with key $2, into directory $3.
sign_repository() {
  local version="$1"
  local key="$2"
  local output_dir="$3"

  mkdir "$temp_dir/input"
  echo "{\"version\":\"$version\"}" > "$temp_dir/input/latest-version.json"

  # clients reject metadata with a lower number than they have seen, the time only grows
  local number
  number="$(date +%s)"
  local expires='in 30 days'

  tuftool create --root "$root_json" --key "$key" \
    --add-targets "$temp_dir/input" --outdir "$temp_dir/signed" \
    --targets-version "$number" --targets-expires "$expires" \
    --snapshot-version "$number" --snapshot-expires "$expires" \
    --timestamp-version "$number" --timestamp-expires "$expires"

  # tuftool makes shortcuts to the input files, -L copies the files themselves
  cp -R -L "$temp_dir/signed" "$output_dir"
}

# Fails if root.json does not trust the key which signed the repository in directory $1.
verify_repository() {
  announced_version "$1" > /dev/null
}

# Keeps the older files, as clients need every N.root.json to follow key changes.
add_to_site() {
  mkdir -p "$site/metadata" "$site/targets"
  cp "$1/metadata/"* "$site/metadata/"
  cp "$1/targets/"* "$site/targets/"
}

main "$@"
