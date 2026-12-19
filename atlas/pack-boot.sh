#!/usr/bin/env bash
# Builds a boot.img from a stock one with only the kernel replaced: same header, ramdisk, DTB and
# command line. Keeps Samsung's SEANDROIDENFORCE magic and adds an unsigned AVB hash footer sized to
# the partition (the stock footer's size, or the stock file size).
# Usage: pack-boot.sh STOCK_BOOT_IMG KERNEL_IMAGE OUT_IMG [--ramdisk RAMDISK]
#   --ramdisk  also replace the ramdisk (for example the Halium boot ramdisk in phase 2)
# Tools: $ATLAS_TOOLS/{mkbootimg,avb} (fetched with atlas/fetch.sh), default ~/.cache/pantheon/atlas/tools
set -euo pipefail

stock="${1:?usage: pack-boot.sh STOCK_BOOT_IMG KERNEL_IMAGE OUT_IMG}"
kernel="${2:?usage: pack-boot.sh STOCK_BOOT_IMG KERNEL_IMAGE OUT_IMG}"
out="${3:?usage: pack-boot.sh STOCK_BOOT_IMG KERNEL_IMAGE OUT_IMG}"
ramdisk=""
if [ "${4:-}" = "--ramdisk" ]; then
  ramdisk="${5:?--ramdisk needs a file}"
  [ -f "$ramdisk" ] || {
    echo "atlas: ramdisk $ramdisk not found" >&2
    exit 1
  }
fi
tools="${ATLAS_TOOLS:-$HOME/.cache/pantheon/atlas/tools}"
mkbootimg="$tools/mkbootimg"
avbtool="$tools/avb/avbtool.py"
[ -f "$mkbootimg/mkbootimg.py" ] && [ -f "$avbtool" ] ||
  "$(dirname "${BASH_SOURCE[0]}")/fetch.sh" "$tools" mkbootimg avb

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Partition size: from the stock AVB footer when there is one.
part_size="$(python3 "$avbtool" info_image --image "$stock" 2>/dev/null | sed -nE 's/^Image size: *([0-9]+) bytes/\1/p' | head -n1)"
part_size="${part_size:-$(stat -c %s "$stock")}"

python3 "$mkbootimg/unpack_bootimg.py" --boot_img "$stock" --out "$work/stock" --format mkbootimg >"$work/args"
# The args file is shell-quoted output from unpack_bootimg; swap the kernel (and ramdisk) paths only.
args="$(sed "s|$work/stock/kernel|$work/kernel|" "$work/args")"
cp "$kernel" "$work/kernel"
if [ -n "$ramdisk" ]; then
  args="${args//$work\/stock\/ramdisk/$work\/ramdisk}"
  cp "$ramdisk" "$work/ramdisk"
fi
eval "python3 \"$mkbootimg/mkbootimg.py\" $args --output \"$work/boot.img\""

if grep -qa SEANDROIDENFORCE "$stock"; then
  printf 'SEANDROIDENFORCE' >>"$work/boot.img"
fi

if ! python3 "$avbtool" add_hash_footer --image "$work/boot.img" --partition_name boot \
  --partition_size "$part_size" --algorithm NONE 2>"$work/avb.err"; then
  echo "atlas: the new boot image does not fit the $part_size byte partition:" >&2
  cat "$work/avb.err" >&2
  exit 1
fi

mv "$work/boot.img" "$out"
echo "atlas: wrote $out ($(stat -c %s "$out") bytes, partition $part_size)"
