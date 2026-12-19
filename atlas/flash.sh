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
echo "atlas: command: odin4 -a $work/AP_atlas.tar --reboot (after odin4 --check-only)"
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
odin4 --check-only -a "$work/AP_atlas.tar" || {
  echo "atlas: odin4 says the archive does not match the phone (or no phone in download mode); nothing flashed" >&2
  exit 1
}
odin4 -a "$work/AP_atlas.tar" --reboot
echo "atlas: flashed; the phone reboots"
