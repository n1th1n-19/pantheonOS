#!/usr/bin/env bash
# Flashes an Atlas boot.img to a Samsung phone in download mode with odin4, after the user types "boot".
# Usage: flash.sh BOOT_IMG [--dry-run]
set -euo pipefail

img="${1:?usage: flash.sh BOOT_IMG [--dry-run]}"
dry_run=0
[ "${2:-}" = "--dry-run" ] && dry_run=1
[ -f "$img" ] || {
  echo "atlas: $img not found" >&2
  exit 1
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cp "$img" "$work/boot.img"
tar -cf "$work/AP_atlas.tar" -C "$work" boot.img

echo "atlas: $(sha256sum "$img" | cut -d' ' -f1)  $img"
echo "atlas: the phone must be in download mode: adb reboot download, or power off, hold Vol Up + Vol Down, plug USB, press Vol Up"
echo "atlas: if it does not boot afterwards: force restart (Vol Down + Power), enter download mode, then"
echo "atlas:   isis/restore.sh <your backup> boot"
echo "atlas: command: odin4 -a $work/AP_atlas.tar --reboot"
[ "$dry_run" -eq 1 ] && exit 0

printf 'Type "boot" to flash it, anything else cancels: '
read -r answer || {
  echo "atlas: no answer; nothing flashed" >&2
  exit 1
}
[ "$answer" = boot ] || {
  echo "atlas: cancelled; nothing flashed" >&2
  exit 1
}
# Download mode takes about 10 s to come up after `adb reboot download`.
wait="${ATLAS_WAIT_SECONDS:-60}"
for ((i = 0; i < wait; i++)); do
  grep -q '^/dev/bus/usb/' <<<"$(odin4 -l 2>/dev/null)" && break
  sleep 1
done
grep -q '^/dev/bus/usb/' <<<"$(odin4 -l 2>/dev/null)" || {
  echo "atlas: no phone in download mode after ${wait}s; nothing flashed" >&2
  exit 1
}
# udev applies odin4's permission rule a moment after the phone appears; opening it sooner fails
# with LIBUSB_ERROR_ACCESS.
sleep "${PANTHEON_USB_SETTLE:-3}"
# One session only: Samsung download mode accepts a single session per entry, so no separate
# --check-only run. odin4 matches every file in the archive against the phone's PIT before writing.
odin4 -a "$work/AP_atlas.tar" --reboot || {
  echo "atlas: odin4 did not flash (see its messages above); restart the phone into download mode before retrying" >&2
  exit 1
}
echo "atlas: flashed; the phone reboots"
