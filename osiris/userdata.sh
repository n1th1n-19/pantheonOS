#!/usr/bin/env bash
# Osiris: builds the phone's userdata image, an ext4 filesystem of the partition's exact size with
# the given files in its root (rootfs.img, android-rootfs.img), as an Android sparse image.
# Usage: userdata.sh --size BYTES --out DIR FILE...   (writes DIR/userdata.img)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
size="" out=""
while [ $# -gt 0 ]; do
  case "$1" in
    --size)
      size="${2:?--size needs bytes}"
      shift 2
      ;;
    --out)
      out="${2:?--out needs a folder}"
      shift 2
      ;;
    *) break ;;
  esac
done
[ -n "$size" ] && [ -n "$out" ] && [ $# -gt 0 ] || {
  echo "usage: userdata.sh --size BYTES --out DIR FILE..." >&2
  exit 2
}

total=0
for f in "$@"; do
  [ -f "$f" ] || {
    echo "osiris: $f not found" >&2
    exit 1
  }
  total=$((total + $(stat -c %s "$f")))
done

# mke2fs -d finds a sparse file's data with FIEMAP; on btrfs, blocks not yet flushed look like holes
# and are silently skipped (seen after patching rootfs.img with debugfs). Flush the inputs first.
sync "$@"

mkdir -p "$out"
work="$(mktemp -d "$out/.userdata.XXXXXX")"
trap 'rm -rf "$work"' EXIT
mkdir "$work/root"
for f in "$@"; do
  cp --reflink=auto "$f" "$work/root/"
done

truncate -s "$size" "$work/userdata.raw"
# orphan_file and metadata_csum_seed are newer than the phone's 4.19 kernel, which then refuses to
# mount the filesystem; e2fsprogs 1.47 turns orphan_file on by default.
if ! mke2fs -q -F -t ext4 -L userdata -O ^orphan_file,^metadata_csum_seed -d "$work/root" \
  "$work/userdata.raw" 2>"$work/mke2fs.err"; then
  echo "osiris: cannot build a $size byte filesystem holding $total bytes of files:" >&2
  cat "$work/mke2fs.err" >&2
  exit 1
fi

python3 "$here/sparse.py" pack "$work/userdata.raw" "$work/userdata.img"
mv "$work/userdata.img" "$out/userdata.img"
echo "osiris: $out/userdata.img ($(stat -c %s "$out/userdata.img") bytes sparse, $size bytes expanded)"
