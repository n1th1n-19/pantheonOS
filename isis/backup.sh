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
declare -A sizes
for row in "${rows[@]}"; do
  name="${row%% *}" sectors="${row##* }"
  bytes=$((sectors * 512))
  if in_list "$name" "$skip"; then
    [ "$dry_run" -eq 1 ] && printf '  %-16s %12s  skip\n' "$name" "$bytes"
    continue
  fi
  names+=("$name")
  sizes[$name]=$bytes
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

# USB links to old phones drop under sustained load, so data moves in chunks that are each hashed on
# both sides and retried after the phone reconnects.
chunk_mb="${ISIS_CHUNK_MB:-16}"
retries="${ISIS_RETRIES:-5}"
retry_delay="${ISIS_RETRY_DELAY:-3}"

# copy_chunk PHONE_PATH INDEX OUT_FILE ATTEMPT: copies one chunk and checks it against the phone's hash.
copy_chunk() {
  local path="$1" k="$2" out="$3" attempt="$4" want got
  local dd_args="dd if=$path bs=1M skip=$((k * chunk_mb)) count=$chunk_mb 2>/dev/null"
  want="$(phone_su "$dd_args | sha256sum" | cut -d' ' -f1)" || return 1
  [ ${#want} -eq 64 ] || return 1
  # On the F13's cable some byte patterns reliably reset the USB link. Odd attempts send the chunk
  # gzip-compressed (fixes most data, found on prism); even attempts send base64, which changes every
  # byte and also gets through data that is already compressed (found on the model files in data.tar).
  if [ $((attempt % 2)) -eq 1 ]; then
    phone_su "$dd_args | gzip -1" | gunzip >"$out" 2>/dev/null || return 1
  else
    phone_su "$dd_args | base64" | base64 -d >"$out" 2>/dev/null || return 1
  fi
  got="$(sha256sum "$out" | cut -d' ' -f1)"
  [ "$got" = "$want" ]
}

# phone_sha256 PHONE_PATH: whole-file hash computed on the phone, retried across reconnects.
phone_sha256() {
  local i h
  for ((i = 1; i <= retries; i++)); do
    h="$(phone_su "sha256sum $1" | cut -d' ' -f1)" || h=""
    if [ ${#h} -eq 64 ]; then
      echo "$h"
      return 0
    fi
    sleep "$retry_delay"
    adb wait-for-device
  done
  return 1
}

# pull_verified PHONE_PATH BYTES DEST LABEL: copies a whole partition or file, chunk by chunk.
pull_verified() {
  local path="$1" bytes="$2" dest="$3" label="$4"
  local chunk_bytes=$((chunk_mb * 1048576)) n k i part want got
  n=$(((bytes + chunk_bytes - 1) / chunk_bytes))
  part="$dest.part"
  : >"$dest"
  for ((k = 0; k < n; k++)); do
    for ((i = 1; ; i++)); do
      copy_chunk "$path" "$k" "$part" "$i" && break
      [ "$i" -lt "$retries" ] || die "copy mismatch for $label chunk $k after $retries tries; check the USB cable and run the backup again"
      note "retry $i/$retries for $label chunk $k (the phone dropped or the copy did not match)" >&2
      sleep "$retry_delay"
      adb wait-for-device
    done
    cat "$part" >>"$dest"
  done
  rm -f "$part"
  want="$(phone_sha256 "$path")" || die "could not hash $label on the phone"
  got="$(sha256sum "$dest" | cut -d' ' -f1)"
  [ "$got" = "$want" ] || die "hash mismatch for $label (phone $want, copy $got); run the backup again"
  echo "$got"
}

manifest_parts=""
for name in "${names[@]}"; do
  pc_hash="$(pull_verified "/dev/block/by-name/$name" "${sizes[$name]}" "$dir/$name.img" "$name")"
  echo "$pc_hash  $name.img" >>"$dir/SHA256SUMS"
  size=$(stat -c %s "$dir/$name.img")
  manifest_parts+="${manifest_parts:+,
}    {\"name\": \"$name\", \"bytes\": $size, \"sha256\": \"$pc_hash\"}"
  note "$name ok"
done

if [ "$with_data" -eq 1 ]; then
  stage=/data/local/tmp/isis-data.tar
  phone_su "tar -cf $stage -C /data debian adb" || die "could not create $stage on the phone"
  data_bytes="$(phone_su "stat -c %s $stage" | tr -d '\r')"
  data_hash="$(pull_verified "$stage" "$data_bytes" "$dir/data.tar" data.tar)"
  phone_su "rm -f $stage"
  echo "$data_hash  data.tar" >>"$dir/SHA256SUMS"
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
