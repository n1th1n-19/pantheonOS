#!/usr/bin/env bash
# Fetches sources listed in atlas/sources.lock at their pinned commits.
# Usage: fetch.sh DEST_DIR NAME...   (each NAME is checked out at DEST_DIR/NAME)
set -euo pipefail

lock="$(dirname "${BASH_SOURCE[0]}")/sources.lock"
dest="${1:?usage: fetch.sh DEST_DIR NAME...}"
shift
[ $# -gt 0 ] || {
  echo "usage: fetch.sh DEST_DIR NAME..." >&2
  exit 2
}

for name in "$@"; do
  line="$(grep -E "^$name\|" "$lock")" || {
    echo "atlas: $name is not in sources.lock" >&2
    exit 1
  }
  IFS='|' read -r _ url commit <<<"$line"
  dir="$dest/$name"
  if [ -d "$dir/.git" ] && [ "$(git -C "$dir" rev-parse HEAD)" = "$commit" ]; then
    continue
  fi
  mkdir -p "$dir"
  git -C "$dir" init -q
  git -C "$dir" fetch -q --depth 1 "$url" "$commit"
  git -C "$dir" checkout -q --detach FETCH_HEAD
  [ "$(git -C "$dir" rev-parse HEAD)" = "$commit" ] || {
    echo "atlas: $name did not check out at $commit" >&2
    exit 1
  }
done
