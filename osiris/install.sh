#!/usr/bin/env bash
# Osiris install: writes PantheonOS to a Samsung phone in download mode. Flashes boot.img (Atlas
# kernel with the Halium ramdisk) and userdata.img (the system images) in one odin4 session.
# This erases Android and everything on the phone's userdata partition.
#
# Usage: install.sh --backup ISIS_BACKUP_DIR --boot BOOT_IMG --userdata USERDATA_IMG [--dry-run]
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
backup="" boot="" userdata="" dry_run=0
while [ $# -gt 0 ]; do
  case "$1" in
    --backup) backup="${2:?}" && shift ;;
    --boot) boot="${2:?}" && shift ;;
    --userdata) userdata="${2:?}" && shift ;;
    --dry-run) dry_run=1 ;;
    *)
      sed -n '6p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
      exit 2
      ;;
  esac
  shift
done
die() {
  echo "osiris: $*" >&2
  exit 1
}
[ -n "$backup" ] && [ -n "$boot" ] && [ -n "$userdata" ] || die "--backup, --boot and --userdata are all required"
for f in "$boot" "$userdata"; do [ -f "$f" ] || die "$f not found"; done

# The way back to Android needs the stock boot image from a backup that still verifies.
"$repo/isis/verify.sh" "$backup" >/dev/null 2>&1 ||
  die "the Isis backup at $backup does not verify; make or fix a backup before installing"
[ -f "$backup/boot.img" ] || die "the backup at $backup has no boot.img"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cp --reflink=auto "$boot" "$work/boot.img"
cp --reflink=auto "$userdata" "$work/userdata.img"
# odin4 checks and writes entries in archive order: userdata.img first, so if the phone rejects its
# name nothing has been written yet (boot.img is already known to match the F13).
tar -cf "$work/AP_pantheon.tar" -C "$work" userdata.img boot.img

cat <<EOF
osiris: this erases Android and everything on the phone's userdata partition, then installs PantheonOS.
osiris:   boot.img      $(sha256sum "$boot" | cut -d' ' -f1)
osiris:   userdata.img  $(sha256sum "$userdata" | cut -d' ' -f1)
osiris: way back: isis/restore.sh $backup boot, then "Wipe data/factory reset" in Samsung recovery
osiris: command: odin4 -a $work/AP_pantheon.tar --reboot
EOF
[ "$dry_run" -eq 1 ] && exit 0

printf 'Type "wipe" to erase Android and install PantheonOS, anything else cancels: '
read -r answer || die "no answer; nothing flashed"
[ "$answer" = wipe ] || die "cancelled; nothing flashed"

wait="${OSIRIS_WAIT_SECONDS:-60}"
for ((i = 0; i < wait; i++)); do
  grep -q '^/dev/bus/usb/' <<<"$(odin4 -l 2>/dev/null)" && break
  sleep 1
done
grep -q '^/dev/bus/usb/' <<<"$(odin4 -l 2>/dev/null)" || die "no phone in download mode after ${wait}s; nothing flashed"
# udev applies odin4's permission rule a moment after the phone appears; opening it sooner fails
# with LIBUSB_ERROR_ACCESS.
sleep "${PANTHEON_USB_SETTLE:-3}"

# One session only: Samsung download mode accepts a single session per entry.
odin4 -a "$work/AP_pantheon.tar" --reboot || die "odin4 did not flash (see above); restart the phone into download mode before retrying"
echo "osiris: installed; the phone reboots into PantheonOS. Connect with: ssh -i ~/.ssh/pantheon_ed25519 pantheon@172.16.42.1"
