#!/usr/bin/env bash
# Osiris: makes PantheonOS's boot.img, the Atlas kernel with Droidian's generic Halium ramdisk
# (pinned in osiris/sources.lock), packed into the phone's stock boot image.
# Usage: bootimg.sh --stock-boot STOCK_BOOT_IMG --kernel ATLAS_IMAGE --out BOOT_IMG
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
lock="${OSIRIS_LOCK:-$here/sources.lock}"
stock="" kernel="" out=""
while [ $# -gt 0 ]; do
  case "$1" in
    --stock-boot) stock="${2:?}" && shift ;;
    --kernel) kernel="${2:?}" && shift ;;
    --out) out="${2:?}" && shift ;;
    *)
      sed -n '4p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
      exit 2
      ;;
  esac
  shift
done
[ -n "$stock" ] && [ -n "$kernel" ] && [ -n "$out" ] || {
  sed -n '4p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
  exit 2
}

IFS='|' read -r _ url sha <<<"$(grep '^halium-initramfs|' "$lock")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

curl -sSfL -o "$work/initramfs.deb" "$url"
echo "$sha  $work/initramfs.deb" | sha256sum -c --quiet - || {
  echo "osiris: the Halium ramdisk package does not match its pinned hash" >&2
  exit 1
}
(cd "$work" && ar x initramfs.deb && tar -xf data.tar.* ./usr/lib/aarch64-linux-gnu/halium-generic-initramfs/initrd.img-halium-generic)
# The F13's bootloader only takes an uncompressed kernel (a gzip kernel boot-loops), which leaves
# about 11 MB for the ramdisk. Dropping udev's PCI and network-vendor name databases (no use on a
# phone) and recompressing with xz gets the stock 16.8 MB ramdisk to about 11 MB. The kernel's xz
# decoder only reads CRC32 checks.
zcat "$work/usr/lib/aarch64-linux-gnu/halium-generic-initramfs/initrd.img-halium-generic" >"$work/initrd.cpio"
python3 "$here/cpio_filter.py" "$work/initrd.cpio" "$work/slim.cpio" \
  usr/lib/udev/hwdb.d/20-pci-vendor-model.hwdb usr/lib/udev/hwdb.d/20-OUI.hwdb >/dev/null
xz -9e --check=crc32 -c "$work/slim.cpio" >"$work/ramdisk.xz"
"$here/../atlas/pack-boot.sh" "$stock" "$kernel" "$out" --ramdisk "$work/ramdisk.xz"
