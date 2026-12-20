#!/usr/bin/env bash
# Applies a phone's kernel patches (PATCH_DIR/*.patch, in name order) to the kernel source tree.
# The tree is first put back to its checked-out commit, so a reused tree, or a changed patch, applies
# cleanly. The tree is Atlas's cache and the build writes to a separate out/ folder.
#
# Usage: apply-patches.sh SRC PATCH_DIR
set -euo pipefail

src="${1:?usage: apply-patches.sh SRC PATCH_DIR}"
dir="${2:?usage: apply-patches.sh SRC PATCH_DIR}"
shopt -s nullglob
patches=("$dir"/*.patch)
[ "${#patches[@]}" -gt 0 ] || exit 0
# git -C runs in SRC, so a relative patch folder must be made absolute first
dir="$(cd "$dir" && pwd)"
patches=("$dir"/*.patch)
git -C "$src" checkout -q -f HEAD -- .
git -C "$src" clean -q -f -d
git -C "$src" apply "${patches[@]}" || {
  echo "atlas: patches do not apply to $src: ${patches[*]##*/}" >&2
  exit 1
}
echo "atlas: applied ${patches[*]##*/}"
