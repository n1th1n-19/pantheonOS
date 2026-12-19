#!/usr/bin/env bash
# Fails when a change would put phone images, firmware archives or big files into git.
# Usage: guard.sh [file...]   (no arguments: every tracked file)
set -euo pipefail

readonly MAX_BYTES=$((5 * 1024 * 1024))
readonly BANNED_RE='\.(img|lz4|tar|tar\.(md5|gz|xz|zst|bz2)|tgz|zip|7z|pit)$'

files=("$@")
if [ ${#files[@]} -eq 0 ]; then
  mapfile -d '' -t files < <(git ls-files -z)
fi

shopt -s nocasematch
bad=0
for f in "${files[@]}"; do
  [ -f "$f" ] || continue
  if [[ "$f" =~ $BANNED_RE ]]; then
    echo "guard: $f is an image or archive; backups and firmware never go in git"
    bad=1
    continue
  fi
  size=$(wc -c <"$f")
  if [ "$size" -gt "$MAX_BYTES" ]; then
    echo "guard: $f is $size bytes, over the 5 MiB limit"
    bad=1
  fi
done
exit "$bad"
