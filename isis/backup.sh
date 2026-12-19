#!/usr/bin/env bash
# Isis backup: copies every partition of a rooted Android phone to this computer over adb,
# and proves each copy matches the phone by comparing SHA-256 hashes taken on both sides.
#
# Usage: backup.sh [--device CODENAME] [--out DIR] [--with-data] [--dry-run]
#   --device     use devices/CODENAME/device.toml instead of matching the phone model
#   --out        parent folder for backups (default ~/pantheon-backups), never inside this repo
#   --with-data  also save /data/debian and /data/adb as data.tar
#   --dry-run    list partitions and sizes, write nothing
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

usage() { sed -n '5,9p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; }

codename="" out="$HOME/pantheon-backups" with_data=0 dry_run=0
while [ $# -gt 0 ]; do
  case "$1" in
    --device)
      codename="${2:?--device needs a codename}"
      shift
      ;;
    --out)
      out="${2:?--out needs a folder}"
      shift
      ;;
    --with-data) with_data=1 ;;
    --dry-run) dry_run=1 ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      usage >&2
      exit 2
      ;;
  esac
  shift
done

out="$(realpath -m "$out")"
case "$out/" in
  "$ISIS_ROOT"/*) die "refusing to write a backup inside the repository ($out); backups hold IMEI and keys" ;;
esac

[ "$(adb get-state 2>/dev/null)" = device ] || die "no phone found; connect it with USB debugging on"

serial="$(adb get-serialno | tr -d '\r')"
model="$(phone_prop ro.product.model)"
fingerprint="$(phone_prop ro.build.fingerprint)"
bootloader="$(phone_prop ro.boot.bootloader)"
dev_file="$(device_file "$model" "$codename")"
note "phone $model ($serial), device file $(rel "$dev_file")"
[[ "$dev_file" == */_template/* ]] && note "no device file matches $model; using the template's generic skip lists"

skip="$(toml_list "$dev_file" skip)"

# name and size in 512-byte sectors, one per line
# Runs on the phone, so the $ expansions must reach it unexpanded.
# shellcheck disable=SC2016
list_cmd='cd /dev/block/by-name && for n in *; do b=$(readlink -f $n); echo $n $(cat /sys/class/block/${b##*/}/size); done'
mapfile -t rows < <(phone_su "$list_cmd" | tr -d '\r')
[ ${#rows[@]} -gt 0 ] || die "could not list partitions; is the phone rooted?"

names=() total=0
for row in "${rows[@]}"; do
  name="${row%% *}" sectors="${row##* }"
  bytes=$((sectors * 512))
  if in_list "$name" "$skip"; then
    [ "$dry_run" -eq 1 ] && printf '  %-16s %12s  skip\n' "$name" "$bytes"
    continue
  fi
  names+=("$name")
  total=$((total + bytes))
  [ "$dry_run" -eq 1 ] && printf '  %-16s %12s\n' "$name" "$bytes"
done

if [ "$dry_run" -eq 1 ]; then
  note "total ${#names[@]} partitions, $total bytes ($((total / 1048576)) MiB); dry run, nothing written"
  exit 0
fi

need=$((total + total / 10))
probe="$out"
while [ ! -d "$probe" ]; do probe="$(dirname "$probe")"; done
free="${ISIS_FREE_BYTES:-$(df -PB1 "$probe" | awk 'NR==2 {print $4}')}"
[ "$free" -ge "$need" ] || die "not enough space in $probe: need $need bytes, have $free"

dir="$out/$serial-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$dir"
chmod 700 "$dir"
note "writing to $dir"

manifest_parts=""
for name in "${names[@]}"; do
  phone_hash="$(phone_su "sha256sum /dev/block/by-name/$name" | cut -d' ' -f1)"
  phone_su "dd if=/dev/block/by-name/$name bs=4M 2>/dev/null" >"$dir/$name.img"
  pc_hash="$(sha256sum "$dir/$name.img" | cut -d' ' -f1)"
  if [ "$pc_hash" != "$phone_hash" ]; then
    die "hash mismatch for $name (phone $phone_hash, copy $pc_hash); run the backup again"
  fi
  echo "$pc_hash  $name.img" >>"$dir/SHA256SUMS"
  size=$(stat -c %s "$dir/$name.img")
  manifest_parts+="${manifest_parts:+,
}    {\"name\": \"$name\", \"bytes\": $size, \"sha256\": \"$pc_hash\"}"
  note "$name ok"
done

if [ "$with_data" -eq 1 ]; then
  phone_su "tar -cf - -C /data debian adb" >"$dir/data.tar"
  (cd "$dir" && sha256sum data.tar >>SHA256SUMS)
  note "data.tar ok"
fi

cat >"$dir/manifest.json" <<EOF
{
  "tool": "isis",
  "date": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "serial": "$serial",
  "model": "$model",
  "fingerprint": "$fingerprint",
  "bootloader": "$bootloader",
  "device_file": "$(rel "$dev_file")",
  "with_data": $([ "$with_data" -eq 1 ] && echo true || echo false),
  "partitions": [
$manifest_parts
  ]
}
EOF
note "done: ${#names[@]} partitions in $dir"
note "check it any time with: isis/verify.sh $dir"
