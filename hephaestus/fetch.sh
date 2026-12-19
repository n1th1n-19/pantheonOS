#!/usr/bin/env bash
# Hephaestus: downloads a pinned prebuilt Halium system image, checks its SHA-256 and extracts
# android-rootfs.img (the image the LXC container boots).
# Usage: fetch.sh NAME OUT_DIR   (writes OUT_DIR/NAME/android-rootfs.img)
set -euo pipefail

lock="${HEPHAESTUS_LOCK:-$(dirname "${BASH_SOURCE[0]}")/halium.lock}"
name="${1:?usage: fetch.sh NAME OUT_DIR}"
out="${2:?usage: fetch.sh NAME OUT_DIR}"

line="$(grep -E "^$name\|" "$lock")" || {
  echo "hephaestus: $name is not in $(basename "$lock")" >&2
  exit 1
}
IFS='|' read -r _ url sha bytes <<<"$line"

dest="$out/$name"
mkdir -p "$dest"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

curl -sSfL --retry 3 -o "$work/image.tar.xz" "$url"
got_bytes=$(stat -c %s "$work/image.tar.xz")
got_sha=$(sha256sum "$work/image.tar.xz" | cut -d' ' -f1)
if [ "$got_sha" != "$sha" ] || [ "$got_bytes" != "$bytes" ]; then
  echo "hephaestus: $name does not match the lock (sha256 $got_sha, $got_bytes bytes); not using it" >&2
  exit 1
fi

tar -xJf "$work/image.tar.xz" -C "$work" system/var/lib/lxc/android/android-rootfs.img
mv "$work/system/var/lib/lxc/android/android-rootfs.img" "$dest/android-rootfs.img"
echo "hephaestus: $dest/android-rootfs.img ($(stat -c %s "$dest/android-rootfs.img") bytes)"
