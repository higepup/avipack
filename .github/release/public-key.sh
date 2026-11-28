#!/usr/bin/env bash
# Prints the updater's minisign public key (the base64 key line of `update::RELEASE_PUBLIC_KEY`).
# Fails while the key is still the `None` placeholder, so no release is signed with a key the app doesn't know.
#   .github/release/public-key.sh
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
file="$root/crates/core/src/update/mod.rs"
[ -f "$file" ] || { echo "error: $file not found (updater, task 030)" >&2; exit 1; }
key=$(sed -n 's/^pub const RELEASE_PUBLIC_KEY: Option<&str> = Some("\([A-Za-z0-9+/=]*\)");$/\1/p' "$file")
if [ -z "$key" ]; then
  echo "error: RELEASE_PUBLIC_KEY in $file is not set to Some(\"<base64 key line>\") (see doc/release.md)" >&2
  exit 1
fi
printf '%s\n' "$key"
