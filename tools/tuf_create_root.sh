#!/usr/bin/env bash
# Creates the signing keys and root.json of the update check, see src/update_check.rs.
# Run it once. Needs tuftool: cargo install tuftool --locked
#
# Usage: tools/tuf_create_root.sh <directory for the keys, outside of this repository>
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "Usage: $0 <directory for the keys, outside of this repository>" >&2
  exit 1
fi

repo_dir="$(cd "$(dirname "$0")/.." && pwd -P)"
embedded_root="$repo_dir/resources/tuf/root.json"

# replacing the root would cut off every released app, as they only trust the keys of the old one
if [[ -s "$embedded_root" ]]; then
  echo "$embedded_root already has content, not replacing it" >&2
  exit 1
fi

# keys are only readable by the current user
umask 077
mkdir -p "$1"
keys_dir="$(cd "$1" && pwd -P)"

if [[ "$keys_dir/" == "$repo_dir/"* ]]; then
  echo "Keys must not be kept inside the repository" >&2
  exit 1
fi

root="$keys_dir/root.json"
root_key="$keys_dir/root.pem"
online_key="$keys_dir/online.pem"

for file in "$root" "$root_key" "$online_key"; do
  if [[ -e "$file" ]]; then
    echo "$file already exists, not replacing it" >&2
    exit 1
  fi
done

tuftool root init "$root"
tuftool root expire "$root" 'in 52 weeks'
for role in root targets snapshot timestamp; do
  tuftool root set-threshold "$root" "$role" 1
done

# the root key is only needed to change root.json, so it stays offline
tuftool root gen-rsa-key "$root" "$root_key" --bits 4096 --role root
# the online key signs releases in CI
tuftool root gen-rsa-key "$root" "$online_key" --bits 4096 \
  --role targets --role snapshot --role timestamp

tuftool root sign "$root" --key "$root_key"

cp "$root" "$embedded_root"
# it is public, unlike the keys
chmod 644 "$embedded_root"

cat <<MESSAGE

Created in $keys_dir:
  root.pem    move it offline and keep a backup, never give it to CI
  online.pem  add it to the GitHub repository secrets
  root.json   public, copied to resources/tuf/root.json - commit that file

root.json expires in 52 weeks, sign a new version before that.
MESSAGE
