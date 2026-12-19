#!/usr/bin/env bash
# Isis restore: flashes one partition image from a verified backup with odin4 (Samsung download mode).
# Refuses bootloader partitions always, and identity partitions (IMEI, keys) without --allow-identity.
#
# Usage: restore.sh BACKUP_DIR PARTITION [--allow-identity] [--dry-run]
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

dir="${1:?usage: restore.sh BACKUP_DIR PARTITION [--allow-identity] [--dry-run]}"
part="${2:?usage: restore.sh BACKUP_DIR PARTITION [--allow-identity] [--dry-run]}"
shift 2
allow_identity=0 dry_run=0
for arg in "$@"; do
  case "$arg" in
    --allow-identity) allow_identity=1 ;;
    --dry-run) dry_run=1 ;;
    *) die "unknown option $arg" ;;
  esac
done

img="$part.img"
[ -f "$dir/$img" ] || die "$dir has no $img"
[ -f "$dir/manifest.json" ] || die "$dir has no manifest.json"

dev_rel="$(sed -nE 's/.*"device_file": "([^"]*)".*/\1/p' "$dir/manifest.json")"
dev_file="$ISIS_ROOT/$dev_rel"
[ -f "$dev_file" ] || die "device file $dev_rel from the manifest is missing"

if in_list "$part" "$(toml_list "$dev_file" bootloader)"; then
  die "$part is a bootloader partition; Isis never writes those (a bad write cannot be recovered)"
fi
if in_list "$part" "$(toml_list "$dev_file" identity)" && [ "$allow_identity" -ne 1 ]; then
  die "$part holds IMEI or device keys; pass --allow-identity to restore it, and only onto the same phone"
fi

grep -E "  $img\$" "$dir/SHA256SUMS" | (cd "$dir" && sha256sum -c --quiet -) ||
  die "$img does not match its recorded hash; not flashing it"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
tarball="$work/AP_$part.tar"
tar -cf "$tarball" -C "$dir" "$img"

note "image $img verified; phone must be in download mode (power off, hold Vol Up + Vol Down, plug USB, press Vol Up)"
note "command: odin4 -a $tarball --reboot (after odin4 --check-only)"
[ "$dry_run" -eq 1 ] && exit 0

printf 'Type the partition name (%s) to flash it, anything else cancels: ' "$part"
read -r answer || die "no answer; nothing flashed"
[ "$answer" = "$part" ] || die "cancelled; nothing flashed"

odin4 --check-only -a "$tarball" || die "odin4 says the archive does not match the phone (or no phone in download mode); nothing flashed"
odin4 -a "$tarball" --reboot
note "flashed $part"
